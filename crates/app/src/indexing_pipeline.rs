use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::stream::{self, StreamExt};
use hex::encode as hex_encode;
use nib_codec::parse_document;
use nib_enrich::EnrichmentEngine;
use nib_etl::metadata::CanonicalMetadata;
use nib_etl::{extract_path, ExtractOptions, ExtractedChunk};
use nib_storage::StorageRepository;
use rayon::prelude::*;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::error::AppError;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "pdf", "epub", "docx", "doc", "txt", "text", "md", "markdown", "html", "htm", "tex", "latex",
    "bib", "bibtex", "ris", "json",
];

pub const REFERENCE_CODEC_EXTENSIONS: &[&str] = &["bib", "bibtex", "ris", "json"];

#[derive(Debug, Clone)]
pub struct DiscoveredFile {
    pub path: PathBuf,
    pub sha256: String,
    pub size: u64,
    pub mtime_ns: i64,
    pub is_reference_codec: bool,
}

#[derive(Debug, Clone)]
pub struct IndexOptions {
    pub enrich: bool,
    pub force: bool,
    pub concurrency: Option<usize>,
    pub batch_size: usize,
    /// Keep source files in place (external) instead of copying them into
    /// content-addressed blob storage.
    pub external: bool,
}

impl Default for IndexOptions {
    fn default() -> Self {
        Self {
            enrich: true,
            force: false,
            concurrency: None,
            batch_size: 500,
            external: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndexStats {
    pub total_discovered: usize,
    pub indexed_documents: usize,
    pub skipped_documents: usize,
    pub ignored_files: usize,
    pub indexed_chunks: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum IndexProgressEvent {
    Discovered(usize),
    Skipped(usize),
    Extracting(PathBuf),
    Enriching(String),
    Error(String),
    BatchedWrite(usize),
    Finished(IndexStats),
}

pub(crate) struct IndexCallbacks<'a> {
    pub(crate) progress: &'a (dyn Fn(IndexProgressEvent) + Sync),
    pub(crate) is_cancelled: &'a (dyn Fn() -> bool + Sync),
}

pub struct ParsedItem {
    pub path: PathBuf,
    pub sha256: String,
    pub metadata: CanonicalMetadata,
    pub chunks: Vec<ExtractedChunk>,
}

pub struct PreparedIndex {
    pub stats: IndexStats,
    pub items: Vec<ParsedItem>,
}

/// Compute SHA-256 and metadata in a single-pass streaming read.
pub fn compute_file_sha256(path: &Path) -> std::io::Result<(String, u64, i64)> {
    let meta = std::fs::metadata(path)?;
    let size = meta.len();
    let mtime_ns = meta
        .modified()
        .and_then(|t| {
            t.duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as i64)
                .map_err(std::io::Error::other)
        })
        .unwrap_or(0);

    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];

    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }

    let hash_hex = hex_encode(hasher.finalize());
    Ok((hash_hex, size, mtime_ns))
}

/// Parse a `.nib_ignore` manifest into gitignore-style patterns.
///
/// Supported syntax: `#` comments, blank lines, `*`, `?`, `**` wildcards,
/// `!` negation. Patterns are matched against `/`-separated paths relative
/// to the ignore file's directory. Returns `Err` for unreadable or
/// malformed manifests.
pub fn parse_nib_ignore(content: &str) -> Result<Vec<String>, AppError> {
    let mut patterns = Vec::new();
    for (idx, raw) in content.lines().enumerate() {
        let line = raw.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(body) = trimmed.strip_prefix('!') {
            let body = body.trim();
            if body.is_empty() {
                return Err(AppError::InvalidInput(format!(
                    "malformed .nib_ignore line {}: empty negation",
                    idx + 1
                )));
            }
            patterns.push(format!("!{body}"));
            continue;
        }
        if trimmed.contains("..") {
            return Err(AppError::InvalidInput(format!(
                "malformed .nib_ignore line {}: '..' is not allowed",
                idx + 1
            )));
        }
        patterns.push(trimmed.to_string());
    }
    Ok(patterns)
}

/// Match a `/`-separated relative path against gitignore-style patterns.
/// The last matching pattern wins; negation (`!`) re-includes a file.
pub fn is_ignored(rel_path: &str, patterns: &[String]) -> bool {
    let normalized = rel_path.trim_start_matches('/');
    let mut ignored = false;
    for raw in patterns {
        let (negate, pattern) = if let Some(body) = raw.strip_prefix('!') {
            (true, body)
        } else {
            (false, raw.as_str())
        };
        if pattern_matches(normalized, pattern) {
            ignored = !negate;
        }
    }
    ignored
}

/// Gitignore-style match: patterns with a separator at the start or middle
/// are anchored to the manifest root; otherwise they match at any depth.
fn pattern_matches(rel: &str, pattern: &str) -> bool {
    let dir_only = pattern.ends_with('/');
    let trimmed = pattern.trim_end_matches('/');
    if trimmed.is_empty() {
        return false;
    }

    let anchored = trimmed.starts_with('/') || trimmed.contains('/');
    let core = trimmed.trim_start_matches('/');

    if anchored {
        if dir_only {
            let segments: Vec<&str> = rel.split('/').collect();
            for end in 1..segments.len() {
                let dir = segments[..end].join("/");
                if wildcard_match(&dir, core) {
                    return true;
                }
            }
            return false;
        }
        return wildcard_match(rel, core) || wildcard_match(&format!("/{rel}"), trimmed);
    }

    if dir_only {
        return rel.split('/').any(|segment| wildcard_match(segment, core));
    }

    if wildcard_match(rel, core) {
        return true;
    }
    let base = rel.rsplit('/').next().unwrap_or(rel);
    wildcard_match(base, core)
}

fn wildcard_match(text: &str, pattern: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    let p: Vec<char> = pattern.chars().collect();
    let (mut ti, mut pi) = (0, 0);
    let (mut star, mut star_ti) = (None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            star_ti = ti;
            if p[pi] == '*' && pi + 1 < p.len() && p[pi + 1] == '*' {
                pi += 1;
            }
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Locate and parse the root ignore manifest for a directory target.
/// Returns `Ok(None)` when no manifest exists.
pub fn load_nib_ignore(root: &Path) -> Result<Option<Vec<String>>, AppError> {
    let path = root.join(".nib_ignore");
    if !path.exists() {
        return Ok(None);
    }
    let content = std::fs::read_to_string(&path).map_err(|e| {
        AppError::InvalidInput(format!("unreadable .nib_ignore in {}: {e}", root.display()))
    })?;
    parse_nib_ignore(&content).map(Some)
}

/// Compute the `/`-separated path of `path` relative to `root`.
fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Filter a directory scan with the root `.nib_ignore` manifest.
/// Files under an ignored root directory are skipped entirely.
pub fn filter_ignored(
    files: Vec<DiscoveredFile>,
    root: &Path,
    patterns: &[String],
) -> Vec<DiscoveredFile> {
    files
        .into_iter()
        .filter(|file| {
            let rel = rel_path(root, &file.path);
            let mut dir = rel.as_str();
            loop {
                if is_ignored(dir, patterns) {
                    return false;
                }
                match dir.rfind('/') {
                    Some(pos) => dir = &dir[..pos],
                    None => break,
                }
            }
            !is_ignored(&rel, patterns)
        })
        .collect()
}

/// Fast parallel directory discovery using Rayon + WalkDir.
///
/// When a directory target contains a root `.nib_ignore` manifest, ignored
/// files (gitignore-style) are excluded and the manifest itself is never
/// ingested. A malformed or unreadable manifest surfaces as a hard error.
/// Returns the discovered files plus the number of files skipped by ignore
/// manifests.
pub fn discover_files(targets: &[PathBuf]) -> Result<(Vec<DiscoveredFile>, usize), AppError> {
    let mut raw_paths = Vec::new();
    let mut ignored_files = 0;

    for target in targets {
        if target.is_file() {
            if is_nib_ignore_path(target) {
                return Err(AppError::InvalidInput(
                    "the .nib_ignore manifest itself cannot be indexed".to_string(),
                ));
            }
            raw_paths.push(target.clone());
        } else if target.is_dir() {
            let ignore_patterns = load_nib_ignore(target)?.unwrap_or_default();
            let mut files_in_dir = Vec::new();
            for entry in WalkDir::new(target).into_iter().filter_map(Result::ok) {
                if entry.file_type().is_file() && !is_nib_ignore_path(entry.path()) {
                    let rel = rel_path(target, entry.path());
                    if !ignore_patterns.is_empty() && is_ignored(&rel, &ignore_patterns) {
                        ignored_files += 1;
                        continue;
                    }
                    files_in_dir.push(entry.into_path());
                }
            }
            raw_paths.extend(files_in_dir);
        }
    }

    Ok((
        raw_paths
            .into_par_iter()
            .filter_map(|path| inspect_file(&path))
            .collect(),
        ignored_files,
    ))
}

fn is_nib_ignore_path(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == ".nib_ignore")
}

fn inspect_file(path: &Path) -> Option<DiscoveredFile> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();

    if !SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
        return None;
    }

    let is_reference_codec = REFERENCE_CODEC_EXTENSIONS.contains(&ext.as_str());
    let (sha256, size, mtime_ns) = compute_file_sha256(path).ok()?;

    Some(DiscoveredFile {
        path: path.to_path_buf(),
        sha256,
        size,
        mtime_ns,
        is_reference_codec,
    })
}

pub struct IndexPipeline {
    enricher: Option<Arc<EnrichmentEngine>>,
}

impl IndexPipeline {
    pub fn new(enricher: Option<Arc<EnrichmentEngine>>) -> Self {
        Self { enricher }
    }

    /// Execute high-speed directory indexing pipeline.
    pub async fn run_pipeline<F>(
        &self,
        conn: &mut Connection,
        attachment_dir: &Path,
        targets: &[PathBuf],
        options: IndexOptions,
        progress_cb: F,
    ) -> Result<IndexStats, AppError>
    where
        F: Fn(IndexProgressEvent) + Sync,
    {
        let (discovered, ignored) = discover_files(targets)?;
        let existing_hashes = existing_document_hashes(conn, &discovered)?;
        let never_cancelled = || false;
        let callbacks = IndexCallbacks {
            progress: &progress_cb,
            is_cancelled: &never_cancelled,
        };
        let mut prepared = self
            .prepare_discovered(
                discovered,
                ignored,
                &existing_hashes,
                &options,
                callbacks.progress,
                callbacks.is_cancelled,
            )
            .await?
            .expect("synchronous indexing cannot be cancelled");
        let batch_size = if options.batch_size == 0 {
            500
        } else {
            options.batch_size
        };

        for chunk in prepared.items.chunks(batch_size) {
            self.persist_batch(
                conn,
                attachment_dir,
                chunk,
                &options,
                &mut prepared.stats,
                &callbacks,
            )?;
        }

        (callbacks.progress)(IndexProgressEvent::Finished(prepared.stats.clone()));
        Ok(prepared.stats)
    }

    pub async fn prepare_discovered<F, C>(
        &self,
        discovered: Vec<DiscoveredFile>,
        ignored_files: usize,
        existing_hashes: &HashSet<String>,
        options: &IndexOptions,
        progress_cb: &F,
        is_cancelled: &C,
    ) -> Result<Option<PreparedIndex>, AppError>
    where
        F: Fn(IndexProgressEvent) + Sync + ?Sized,
        C: Fn() -> bool + Sync + ?Sized,
    {
        let mut stats = IndexStats {
            total_discovered: discovered.len(),
            ignored_files,
            ..Default::default()
        };
        progress_cb(IndexProgressEvent::Discovered(discovered.len()));

        let mut to_process = Vec::new();
        for file in discovered {
            if !options.force && existing_hashes.contains(&file.sha256) {
                stats.skipped_documents += 1;
            } else {
                to_process.push(file);
            }
        }
        progress_cb(IndexProgressEvent::Skipped(stats.skipped_documents));

        if is_cancelled() {
            return Ok(None);
        }

        let parse_items = || {
            to_process
                .par_iter()
                .map(|df| {
                    if is_cancelled() {
                        return Err("index cancelled".to_string());
                    }
                    progress_cb(IndexProgressEvent::Extracting(df.path.clone()));
                    if df.is_reference_codec {
                        let content = match std::fs::read_to_string(&df.path) {
                            Ok(c) => c,
                            Err(e) => return Err(format!("failed reading {:?}: {}", df.path, e)),
                        };
                        match parse_document("auto", &content) {
                            Ok(mut docs) => {
                                let metadata = docs
                                    .pop()
                                    .unwrap_or_else(nib_codec::empty_canonical_metadata);
                                Ok(ParsedItem {
                                    path: df.path.clone(),
                                    sha256: df.sha256.clone(),
                                    metadata,
                                    chunks: Vec::new(),
                                })
                            }
                            Err(e) => Err(format!("failed parsing reference {:?}: {}", df.path, e)),
                        }
                    } else {
                        let opts = ExtractOptions::default();
                        match extract_path(&df.path, &opts) {
                            Ok(ext_doc) => Ok(ParsedItem {
                                path: df.path.clone(),
                                sha256: df.sha256.clone(),
                                metadata: ext_doc.metadata,
                                chunks: ext_doc.chunks,
                            }),
                            Err(e) => Err(format!("failed extracting {:?}: {}", df.path, e)),
                        }
                    }
                })
                .collect::<Vec<_>>()
        };

        let parsed_items = if let Some(concurrency) = options.concurrency.filter(|value| *value > 0)
        {
            rayon::ThreadPoolBuilder::new()
                .num_threads(concurrency)
                .build()
                .map_err(|error| AppError::Other(format!("invalid indexing concurrency: {error}")))?
                .install(parse_items)
        } else {
            parse_items()
        };

        if is_cancelled() {
            return Ok(None);
        }

        let enrichment_limit = options.concurrency.filter(|value| *value > 0).unwrap_or(8);
        let enrich_enabled = options.enrich;
        let enricher = self.enricher.clone();
        let mut enriched_items = stream::iter(parsed_items.into_iter().enumerate())
            .map(|(index, item_res)| {
                let enricher = enricher.clone();
                async move {
                    let result = match item_res {
                        Ok(mut item) => {
                            if is_cancelled() {
                                Err("index cancelled".to_string())
                            } else {
                                if enrich_enabled {
                                    if let Some(ref enricher) = enricher {
                                        progress_cb(IndexProgressEvent::Enriching(
                                            item.metadata.title.clone(),
                                        ));
                                        if let Ok(enriched) = enricher.enrich(&item.metadata).await
                                        {
                                            item.metadata = enriched.metadata;
                                        }
                                    }
                                }
                                if is_cancelled() {
                                    Err("index cancelled".to_string())
                                } else {
                                    Ok(item)
                                }
                            }
                        }
                        Err(error) => Err(error),
                    };
                    (index, result)
                }
            })
            .buffer_unordered(enrichment_limit)
            .collect::<Vec<_>>()
            .await;
        enriched_items.sort_unstable_by_key(|(index, _)| *index);

        let mut final_items = Vec::new();
        for (_, item_res) in enriched_items {
            match item_res {
                Ok(item) => final_items.push(item),
                Err(e) if e == "index cancelled" => return Ok(None),
                Err(e) => {
                    progress_cb(IndexProgressEvent::Error(e.clone()));
                    stats.errors.push(e);
                }
            }
        }

        Ok(Some(PreparedIndex {
            stats,
            items: final_items,
        }))
    }

    pub(crate) fn persist_batch(
        &self,
        conn: &mut Connection,
        attachment_dir: &Path,
        items: &[ParsedItem],
        options: &IndexOptions,
        stats: &mut IndexStats,
        callbacks: &IndexCallbacks<'_>,
    ) -> Result<bool, AppError> {
        if (callbacks.is_cancelled)() {
            return Ok(false);
        }

        let mut repo = StorageRepository::new(conn);
        for item in items {
            let path_str = item.path.to_string_lossy().to_string();
            let size = std::fs::metadata(&item.path)
                .map(|m| m.len() as i64)
                .unwrap_or(0);
            let (stored_path, blob_path, mtime_ns) = if options.external {
                let mtime_ns = std::fs::metadata(&item.path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos() as i64)
                    .unwrap_or(0);
                (path_str.clone(), None, mtime_ns)
            } else {
                let (_hash, _size, rel) =
                    crate::attachments::save_blob_file(attachment_dir, &item.path)?;
                (path_str.clone(), Some(rel), 0)
            };
            let doc_id = repo.insert_document(&item.sha256, &path_str, &stored_path)?;
            repo.upsert_canonical_metadata(doc_id, &item.metadata)?;
            let item_id = repo.upsert_library_item(Some(&item.sha256), &item.metadata)?;
            let mime = crate::attachments::detect_mime_type(&path_str);
            let _ = repo.add_attachment(&nib_storage::AttachmentInput {
                document_id: doc_id,
                item_id: Some(item_id),
                path: stored_path.clone(),
                mime_type: mime,
                size,
                sha256: item.sha256.clone(),
                blob_path: blob_path.clone(),
            });

            if options.external {
                repo.ensure_external_file(&nib_storage::ExternalFileRecord {
                    document_id: doc_id,
                    item_id,
                    role: "document_source".to_string(),
                    original_path: path_str.clone(),
                    current_path: stored_path,
                    sha256: item.sha256.clone(),
                    size,
                    mtime_ns,
                    path_version: 1,
                    state: "active".to_string(),
                    ..Default::default()
                })?;
            }

            if !item.chunks.is_empty() {
                let rev_id =
                    repo.create_revision(doc_id, nib_etl::EXTRACTOR_VERSION, &item.sha256)?;
                repo.insert_chunks_batch(rev_id, &item.chunks)?;
                stats.indexed_chunks += item.chunks.len();
            }

            stats.indexed_documents += 1;
        }
        (callbacks.progress)(IndexProgressEvent::BatchedWrite(items.len()));
        Ok(true)
    }
}

pub fn existing_document_hashes(
    conn: &mut Connection,
    discovered: &[DiscoveredFile],
) -> Result<HashSet<String>, AppError> {
    let repo = StorageRepository::new(conn);
    let mut hashes = HashSet::new();
    for file in discovered {
        if repo.get_document_by_sha256(&file.sha256)?.is_some() {
            hashes.insert(file.sha256.clone());
        }
    }
    Ok(hashes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignore_parses_comments_and_negations() {
        let patterns =
            parse_nib_ignore("# drafts\n\n*.tmp\n!keep.tmp\n/vendor/**\nnotes/private/\n").unwrap();
        assert_eq!(
            patterns,
            vec![
                "*.tmp".to_string(),
                "!keep.tmp".to_string(),
                "/vendor/**".to_string(),
                "notes/private/".to_string()
            ]
        );
    }

    #[test]
    fn ignore_rejects_malformed_manifests() {
        assert!(parse_nib_ignore("!").is_err());
        assert!(parse_nib_ignore("a/../b").is_err());
    }

    #[test]
    fn ignore_matches_basename_patterns_at_any_depth() {
        let patterns = vec!["*.tmp".to_string()];
        assert!(is_ignored("draft.tmp", &patterns));
        assert!(is_ignored("notes/draft.tmp", &patterns));
        assert!(!is_ignored("draft.txt", &patterns));
    }

    #[test]
    fn ignore_matches_anchored_patterns() {
        let patterns = vec!["/vendor/".to_string(), "notes/private/".to_string()];
        assert!(is_ignored("vendor/x.pdf", &patterns));
        assert!(is_ignored("notes/private/paper.pdf", &patterns));
        assert!(!is_ignored("other/vendor/x.pdf", &patterns));
        assert!(!is_ignored("notes/public/paper.pdf", &patterns));
    }

    #[test]
    fn ignore_negation_wins_when_last() {
        let patterns = vec!["*.pdf".to_string(), "!final.pdf".to_string()];
        assert!(is_ignored("a.pdf", &patterns));
        assert!(!is_ignored("final.pdf", &patterns));
    }

    #[test]
    fn ignore_wildcards_and_globs() {
        let patterns = vec![
            "**/drafts/**".to_string(),
            "papers/2026/?esearch.pdf".to_string(),
        ];
        assert!(is_ignored("a/b/drafts/c.pdf", &patterns));
        assert!(is_ignored("papers/2026/Research.pdf", &patterns));
        assert!(!is_ignored("papers/2026/paper.pdf", &patterns));
    }

    #[test]
    fn discover_honors_nib_ignore_and_skips_manifest() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("a.pdf"), b"a").unwrap();
        std::fs::write(dir.path().join("b.tmp"), b"b").unwrap();
        std::fs::write(dir.path().join("sub/c.pdf"), b"c").unwrap();
        std::fs::write(dir.path().join("sub/d.tmp"), b"d").unwrap();
        std::fs::write(dir.path().join(".nib_ignore"), "*.tmp\n").unwrap();

        let (files, ignored) = discover_files(&[dir.path().to_path_buf()]).unwrap();
        assert_eq!(ignored, 2);
        let names: Vec<_> = files
            .iter()
            .map(|f| f.path.to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().any(|n| n.ends_with("a.pdf")));
        assert!(names.iter().any(|n| n.ends_with("sub/c.pdf")));
        assert!(!names.iter().any(|n| n.ends_with(".tmp")));
        assert!(!names.iter().any(|n| n.ends_with(".nib_ignore")));
    }

    #[test]
    fn discover_rejects_manifest_target() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".nib_ignore"), "# empty\n").unwrap();
        assert!(discover_files(&[dir.path().join(".nib_ignore")]).is_err());
    }

    #[test]
    fn discover_errors_on_malformed_manifest() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".nib_ignore"), "a/../b\n").unwrap();
        std::fs::write(dir.path().join("x.pdf"), b"x").unwrap();
        assert!(discover_files(&[dir.path().to_path_buf()]).is_err());
    }
}
