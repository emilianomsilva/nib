use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hex::encode as hex_encode;
use rayon::prelude::*;
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use toth_codec::parse_document;
use toth_enrich::EnrichmentEngine;
use toth_etl::metadata::CanonicalMetadata;
use toth_etl::{extract_path, ExtractOptions, ExtractedChunk};
use toth_storage::StorageRepository;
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
}

impl Default for IndexOptions {
    fn default() -> Self {
        Self {
            enrich: true,
            force: false,
            concurrency: None,
            batch_size: 500,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct IndexStats {
    pub total_discovered: usize,
    pub indexed_documents: usize,
    pub skipped_documents: usize,
    pub indexed_chunks: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum IndexProgressEvent {
    Discovered(usize),
    Extracting(PathBuf),
    Enriching(String),
    BatchedWrite(usize),
    Finished(IndexStats),
}

pub struct ParsedItem {
    pub path: PathBuf,
    pub sha256: String,
    pub metadata: CanonicalMetadata,
    pub chunks: Vec<ExtractedChunk>,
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

/// Fast parallel directory discovery using Rayon + WalkDir.
pub fn discover_files(targets: &[PathBuf]) -> Vec<DiscoveredFile> {
    let mut raw_paths = Vec::new();

    for target in targets {
        if target.is_file() {
            raw_paths.push(target.clone());
        } else if target.is_dir() {
            for entry in WalkDir::new(target).into_iter().filter_map(Result::ok) {
                if entry.file_type().is_file() {
                    raw_paths.push(entry.into_path());
                }
            }
        }
    }

    raw_paths
        .into_par_iter()
        .filter_map(|path| inspect_file(&path))
        .collect()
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
        targets: &[PathBuf],
        options: IndexOptions,
        mut progress_cb: F,
    ) -> Result<IndexStats, AppError>
    where
        F: FnMut(IndexProgressEvent),
    {
        let mut stats = IndexStats::default();

        // 1. Parallel discovery
        let discovered = discover_files(targets);
        stats.total_discovered = discovered.len();
        progress_cb(IndexProgressEvent::Discovered(discovered.len()));

        if discovered.is_empty() {
            progress_cb(IndexProgressEvent::Finished(stats.clone()));
            return Ok(stats);
        }

        // 2. Fast mtime / hash skip
        let to_process: Vec<DiscoveredFile> = if options.force {
            discovered
        } else {
            let repo = StorageRepository::new(conn);
            let mut pending = Vec::new();
            for file in discovered {
                if let Ok(Some(_)) = repo.get_document_by_sha256(&file.sha256) {
                    stats.skipped_documents += 1;
                } else {
                    pending.push(file);
                }
            }
            pending
        };

        if to_process.is_empty() {
            progress_cb(IndexProgressEvent::Finished(stats.clone()));
            return Ok(stats);
        }

        // 3. Parallel Rayon extraction
        for df in &to_process {
            progress_cb(IndexProgressEvent::Extracting(df.path.clone()));
        }
        let parsed_items: Vec<Result<ParsedItem, String>> = to_process
            .par_iter()
            .map(|df| {
                if df.is_reference_codec {
                    let content = match std::fs::read_to_string(&df.path) {
                        Ok(c) => c,
                        Err(e) => return Err(format!("failed reading {:?}: {}", df.path, e)),
                    };
                    match parse_document("auto", &content) {
                        Ok(mut docs) => {
                            let metadata = docs
                                .pop()
                                .unwrap_or_else(toth_codec::empty_canonical_metadata);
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
            .collect();

        // 4. Enrichment
        let mut final_items = Vec::new();
        for item_res in parsed_items {
            match item_res {
                Ok(mut item) => {
                    if options.enrich {
                        if let Some(ref enricher) = self.enricher {
                            progress_cb(IndexProgressEvent::Enriching(item.metadata.title.clone()));
                            if let Ok(enriched) = enricher.enrich(&item.metadata).await {
                                item.metadata = enriched.metadata;
                            }
                        }
                    }
                    final_items.push(item);
                }
                Err(e) => {
                    stats.errors.push(e);
                }
            }
        }

        // 5. Batched database persistence
        let batch_size = if options.batch_size == 0 {
            500
        } else {
            options.batch_size
        };

        for chunk in final_items.chunks(batch_size) {
            let mut repo = StorageRepository::new(conn);
            for item in chunk {
                let path_str = item.path.to_string_lossy().to_string();
                let doc_id = repo.insert_document(&item.sha256, &path_str, &path_str)?;
                repo.upsert_canonical_metadata(doc_id, &item.metadata)?;
                let item_id = repo.upsert_library_item(Some(&item.sha256), &item.metadata)?;
                let size = std::fs::metadata(&item.path)
                    .map(|m| m.len() as i64)
                    .unwrap_or(0);
                let mime = crate::attachments::detect_mime_type(&path_str);
                let _ = repo.add_attachment(&toth_storage::AttachmentInput {
                    document_id: doc_id,
                    item_id: Some(item_id),
                    path: path_str,
                    mime_type: mime,
                    size,
                    sha256: item.sha256.clone(),
                    blob_path: None,
                });

                if !item.chunks.is_empty() {
                    let rev_id =
                        repo.create_revision(doc_id, toth_etl::EXTRACTOR_VERSION, &item.sha256)?;
                    repo.insert_chunks_batch(rev_id, &item.chunks)?;
                    stats.indexed_chunks += item.chunks.len();
                }

                stats.indexed_documents += 1;
            }
            progress_cb(IndexProgressEvent::BatchedWrite(chunk.len()));
        }

        progress_cb(IndexProgressEvent::Finished(stats.clone()));
        Ok(stats)
    }
}
