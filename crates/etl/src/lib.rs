//! Deterministic document extraction and chunking.
//!
//! The crate is deliberately a pure boundary: it reads a document, derives
//! metadata and chunks, and returns a serializable result. Persistence and
//! enrichment belong to higher-level application crates.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::metadata::{CanonicalMetadata, FieldProvenance, PaperMeta};

pub mod chunking;
pub mod metadata;
pub mod tree;

pub const ETL_SCHEMA_VERSION: u32 = 1;
pub const EXTRACTOR_VERSION: &str = "etl-v1";
pub const DEFAULT_MAX_CHUNK_CHARS: usize = 2_048;
pub const DEFAULT_CHUNK_OVERLAP_CHARS: usize = 256;
pub const DEFAULT_MAX_INPUT_BYTES: u64 = 512 * 1024 * 1024;

/// Stable limit identifiers used by errors and machine clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitKind {
    MaxInputBytes,
    MaxChunkChars,
    MaxChunks,
    MaxArchiveEntries,
    MaxArchiveBytes,
}

/// Stable chunk classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChunkKind {
    Paragraph,
    ListItem,
    TableRow,
    TocEntry,
}

impl ChunkKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::ListItem => "list_item",
            Self::TableRow => "table_row",
            Self::TocEntry => "toc_entry",
        }
    }
}

/// Stable warning classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WarningCode {
    ScannedOrEmptyText,
    UnsupportedConstruct,
}

impl WarningCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ScannedOrEmptyText => "SCANNED_OR_EMPTY_TEXT",
            Self::UnsupportedConstruct => "UNSUPPORTED_CONSTRUCT",
        }
    }
}

/// Formats understood by the extractor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentFormat {
    Txt,
    Markdown,
    Html,
    Pdf,
    Epub,
    Docx,
    Doc,
    Tex,
}

impl DocumentFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Markdown => "md",
            Self::Html => "html",
            Self::Pdf => "pdf",
            Self::Epub => "epub",
            Self::Docx => "docx",
            Self::Doc => "doc",
            Self::Tex => "tex",
        }
    }
}

/// Supported extensions, including common aliases.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "txt", "text", "md", "markdown", "html", "htm", "pdf", "epub", "docx", "doc", "tex", "latex",
];

/// Resource limits applied before and during extraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractionLimits {
    pub max_input_bytes: u64,
    pub max_chunk_chars: usize,
    pub chunk_overlap_chars: usize,
    pub max_chunks: usize,
    pub max_archive_entries: usize,
    pub max_archive_bytes: u64,
}

impl Default for ExtractionLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: DEFAULT_MAX_INPUT_BYTES,
            max_chunk_chars: DEFAULT_MAX_CHUNK_CHARS,
            chunk_overlap_chars: DEFAULT_CHUNK_OVERLAP_CHARS,
            max_chunks: 100_000,
            max_archive_entries: 10_000,
            max_archive_bytes: 1024 * 1024 * 1024,
        }
    }
}

/// Options are validated at the extraction boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractOptions {
    pub extractor_version: String,
    pub limits: ExtractionLimits,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            extractor_version: EXTRACTOR_VERSION.into(),
            limits: ExtractionLimits::default(),
        }
    }
}

/// A stable warning emitted when extraction is useful but incomplete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractionWarning {
    pub code: WarningCode,
    pub message: String,
}

/// Structured extraction failures.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum EtlError {
    #[error("I/O error while reading {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("unsupported document format: {0}")]
    UnsupportedFormat(String),
    #[error("invalid extraction options: {0}")]
    InvalidOptions(String),
    #[error("resource limit {limit:?} exceeded: {actual}")]
    InputLimit { limit: LimitKind, actual: u64 },
    #[error("document is not valid UTF-8: {0}")]
    InvalidUtf8(String),
    #[error("failed to parse {format}: {message}")]
    Parse { format: String, message: String },
    #[error("no extractable text was found in {format}")]
    NoText { format: String },
    #[error("required document helper is unavailable: {0}")]
    DependencyUnavailable(String),
}

/// A section summary retained for clients that need navigation without parsing chunks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionSummary {
    pub path: Vec<String>,
    pub char_count: usize,
}

/// A deterministic section-aware chunk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedChunk {
    pub ordinal: u64,
    pub text: String,
    pub section: Vec<String>,
    pub kind: ChunkKind,
}

/// Provenance for the source file and extracted representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceInfo {
    pub format: DocumentFormat,
    pub byte_len: u64,
}

/// Complete output of one extraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedDocument {
    pub schema_version: u32,
    pub extractor_version: String,
    pub sha256: String,
    pub source: SourceInfo,
    pub metadata: CanonicalMetadata,
    pub sections: Vec<SectionSummary>,
    pub chunks: Vec<ExtractedChunk>,
    pub warnings: Vec<ExtractionWarning>,
}

/// Metadata-only output used by the staged analysis pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyzedDocument {
    pub schema_version: u32,
    pub extractor_version: String,
    pub sha256: String,
    pub source: SourceInfo,
    pub metadata: CanonicalMetadata,
    pub warnings: Vec<ExtractionWarning>,
}

/// Chunk-only output used after metadata enrichment has been persisted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkedDocument {
    pub schema_version: u32,
    pub extractor_version: String,
    pub sha256: String,
    pub source: SourceInfo,
    pub sections: Vec<SectionSummary>,
    pub chunks: Vec<ExtractedChunk>,
    pub warnings: Vec<ExtractionWarning>,
}

struct PreparedDocument {
    schema_version: u32,
    extractor_version: String,
    sha256: String,
    source: SourceInfo,
    metadata: CanonicalMetadata,
    text: String,
    warnings: Vec<ExtractionWarning>,
}

/// Return the format implied by a path extension.
pub fn detect_format(path: impl AsRef<Path>) -> Option<DocumentFormat> {
    match path
        .as_ref()
        .extension()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "txt" | "text" => Some(DocumentFormat::Txt),
        "md" | "markdown" => Some(DocumentFormat::Markdown),
        "html" | "htm" => Some(DocumentFormat::Html),
        "pdf" => Some(DocumentFormat::Pdf),
        "epub" => Some(DocumentFormat::Epub),
        "docx" => Some(DocumentFormat::Docx),
        "doc" => Some(DocumentFormat::Doc),
        "tex" | "latex" => Some(DocumentFormat::Tex),
        _ => None,
    }
}

pub fn is_supported(path: impl AsRef<Path>) -> bool {
    detect_format(path).is_some()
}

/// Extract one local file. The file is read once, hashed, and then decoded.
pub fn extract_path(
    path: impl AsRef<Path>,
    options: &ExtractOptions,
) -> Result<ExtractedDocument, EtlError> {
    let path = path.as_ref().to_path_buf();
    extract_path_with_name(&path, &path, options)
}

/// Extract a local file while using a caller-provided name for format
/// detection and metadata. This is needed when the stored file has a
/// content-addressed name without an extension, such as an uploaded PDF.
pub fn extract_path_with_name(
    source_path: impl AsRef<Path>,
    name: impl AsRef<Path>,
    options: &ExtractOptions,
) -> Result<ExtractedDocument, EtlError> {
    let path = source_path.as_ref();
    let name = name.as_ref();
    let bytes = read_path_bytes(path, options)?;
    extract_bytes_with_path(name, &bytes, options)
}

/// Analyze a local file without creating chunks.
pub fn analyze_path(
    path: impl AsRef<Path>,
    options: &ExtractOptions,
) -> Result<AnalyzedDocument, EtlError> {
    let path = path.as_ref().to_path_buf();
    analyze_path_with_name(&path, &path, options)
}

/// Analyze a local file while using a caller-provided name for format detection.
pub fn analyze_path_with_name(
    source_path: impl AsRef<Path>,
    name: impl AsRef<Path>,
    options: &ExtractOptions,
) -> Result<AnalyzedDocument, EtlError> {
    let bytes = read_path_bytes(source_path.as_ref(), options)?;
    analyze_bytes_with_path(name.as_ref(), &bytes, options)
}

/// Analyze already-loaded bytes without creating chunks.
pub fn analyze_bytes(
    name: impl AsRef<Path>,
    bytes: &[u8],
    options: &ExtractOptions,
) -> Result<AnalyzedDocument, EtlError> {
    analyze_bytes_with_path(name.as_ref(), bytes, options)
}

/// Chunk a local file without returning metadata.
pub fn chunk_path_with_name(
    source_path: impl AsRef<Path>,
    name: impl AsRef<Path>,
    options: &ExtractOptions,
) -> Result<ChunkedDocument, EtlError> {
    let bytes = read_path_bytes(source_path.as_ref(), options)?;
    chunk_bytes_with_path(name.as_ref(), &bytes, options)
}

/// Chunk already-loaded bytes without returning metadata.
pub fn chunk_bytes(
    name: impl AsRef<Path>,
    bytes: &[u8],
    options: &ExtractOptions,
) -> Result<ChunkedDocument, EtlError> {
    chunk_bytes_with_path(name.as_ref(), bytes, options)
}

/// Extract already-loaded bytes, useful for services and deterministic tests.
pub fn extract_bytes(
    name: impl AsRef<Path>,
    bytes: &[u8],
    options: &ExtractOptions,
) -> Result<ExtractedDocument, EtlError> {
    validate_options(options)?;
    extract_bytes_with_path(name.as_ref(), bytes, options)
}

fn extract_bytes_with_path(
    path: &Path,
    bytes: &[u8],
    options: &ExtractOptions,
) -> Result<ExtractedDocument, EtlError> {
    let prepared = prepare_bytes(path, bytes, options)?;
    let PreparedDocument {
        schema_version,
        extractor_version,
        sha256,
        source,
        metadata,
        text,
        warnings,
    } = prepared;
    let (chunks, sections) = chunk_parts(source.format, &text, options)?;
    Ok(ExtractedDocument {
        schema_version,
        extractor_version,
        sha256,
        source,
        metadata,
        sections,
        chunks,
        warnings,
    })
}

fn read_path_bytes(path: &Path, options: &ExtractOptions) -> Result<Vec<u8>, EtlError> {
    validate_options(options)?;
    let declared_size = fs::metadata(path)
        .map_err(|source| EtlError::Io {
            path: path.to_path_buf(),
            source,
        })?
        .len();
    if declared_size > options.limits.max_input_bytes {
        return Err(EtlError::InputLimit {
            limit: LimitKind::MaxInputBytes,
            actual: declared_size,
        });
    }
    let file = fs::File::open(path).map_err(|source| EtlError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut bytes = Vec::new();
    file.take(options.limits.max_input_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|source| EtlError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    if bytes.len() as u64 > options.limits.max_input_bytes {
        return Err(EtlError::InputLimit {
            limit: LimitKind::MaxInputBytes,
            actual: bytes.len() as u64,
        });
    }
    Ok(bytes)
}

fn analyze_bytes_with_path(
    path: &Path,
    bytes: &[u8],
    options: &ExtractOptions,
) -> Result<AnalyzedDocument, EtlError> {
    let prepared = prepare_bytes(path, bytes, options)?;
    Ok(AnalyzedDocument {
        schema_version: prepared.schema_version,
        extractor_version: prepared.extractor_version,
        sha256: prepared.sha256,
        source: prepared.source,
        metadata: prepared.metadata,
        warnings: prepared.warnings,
    })
}

fn chunk_bytes_with_path(
    path: &Path,
    bytes: &[u8],
    options: &ExtractOptions,
) -> Result<ChunkedDocument, EtlError> {
    let prepared = prepare_bytes(path, bytes, options)?;
    let (chunks, sections) = chunk_parts(prepared.source.format, &prepared.text, options)?;
    Ok(ChunkedDocument {
        schema_version: prepared.schema_version,
        extractor_version: prepared.extractor_version,
        sha256: prepared.sha256,
        source: prepared.source,
        sections,
        chunks,
        warnings: prepared.warnings,
    })
}

fn prepare_bytes(
    path: &Path,
    bytes: &[u8],
    options: &ExtractOptions,
) -> Result<PreparedDocument, EtlError> {
    validate_options(options)?;
    if bytes.len() as u64 > options.limits.max_input_bytes {
        return Err(EtlError::InputLimit {
            limit: LimitKind::MaxInputBytes,
            actual: bytes.len() as u64,
        });
    }
    let format = detect_format(path).ok_or_else(|| {
        EtlError::UnsupportedFormat(
            path.extension()
                .and_then(|x| x.to_str())
                .unwrap_or_default()
                .to_owned(),
        )
    })?;
    let sha256 = sha256_hex(bytes);
    let (text, mut warnings) = decode(format, path, bytes, options)?;
    if text.trim().is_empty() {
        return Err(EtlError::NoText {
            format: format.extension().into(),
        });
    }
    let metadata = match format {
        DocumentFormat::Pdf => {
            let total_pages = estimate_pdf_pages(bytes);
            let mut meta = metadata::extract_pdf_metadata(path, bytes, &text, total_pages);
            meta.provenance.insert(
                "source_type".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "format".into(),
                },
            );
            meta
        }
        DocumentFormat::Epub => {
            let mut meta = extract_epub_metadata_from_bytes(bytes);
            if meta.title.is_empty() {
                let simple = metadata(&text, format);
                meta.title = simple.title;
            }
            meta.provenance.insert(
                "source_type".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "format".into(),
                },
            );
            meta
        }
        DocumentFormat::Html => {
            let mut meta = extract_html_metadata_from_str(std::str::from_utf8(bytes).unwrap_or(""));
            if meta.title.is_empty() {
                let simple = metadata(&text, format);
                meta.title = simple.title;
            }
            meta.provenance.insert(
                "source_type".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "format".into(),
                },
            );
            meta
        }
        _ => {
            let mut meta = metadata(&text, format);
            meta.provenance.insert(
                "source_type".into(),
                FieldProvenance {
                    source: "etl".into(),
                    field: "format".into(),
                },
            );
            meta
        }
    };

    let mut meta = metadata;
    let dt = crate::metadata::classify_document_type(&meta);
    meta.source_type = Some(dt.key().to_string());
    crate::metadata::populate_type_specific(&mut meta);

    if format == DocumentFormat::Pdf && !text.chars().any(|c| c.is_alphanumeric()) {
        warnings.push(ExtractionWarning {
            code: WarningCode::ScannedOrEmptyText,
            message: "PDF contained no useful text; OCR is not performed".into(),
        });
    }

    Ok(PreparedDocument {
        schema_version: ETL_SCHEMA_VERSION,
        extractor_version: options.extractor_version.clone(),
        sha256,
        source: SourceInfo {
            format,
            byte_len: bytes.len() as u64,
        },
        metadata: meta,
        text,
        warnings,
    })
}

fn chunk_parts(
    format: DocumentFormat,
    text: &str,
    options: &ExtractOptions,
) -> Result<(Vec<ExtractedChunk>, Vec<SectionSummary>), EtlError> {
    let (chunks, sections) = if format == DocumentFormat::Pdf {
        let tree = parse_markdown_to_tree(text);
        let chunks = chunking::chunk_document_with_limits(
            &tree,
            options.limits.max_chunk_chars,
            options.limits.chunk_overlap_chars,
            options.limits.max_chunks,
        )?;
        let sections = build_section_summaries(&tree);
        (chunks, sections)
    } else {
        chunk_text(
            text,
            options.limits.max_chunk_chars,
            options.limits.chunk_overlap_chars,
            options.limits.max_chunks,
        )?
    };

    if chunks.is_empty() {
        return Err(EtlError::NoText {
            format: format.extension().into(),
        });
    }
    Ok((chunks, sections))
}

fn estimate_pdf_pages(bytes: &[u8]) -> usize {
    let text = std::str::from_utf8(bytes).unwrap_or("");
    let re = regex::Regex::new(r"/Type\s*/Page[^s]").unwrap();
    re.find_iter(text).count().max(1)
}

fn validate_options(options: &ExtractOptions) -> Result<(), EtlError> {
    if options.extractor_version.trim().is_empty() {
        return Err(EtlError::InvalidOptions(
            "extractor_version must not be empty".into(),
        ));
    }
    if options.limits.max_chunk_chars == 0 || options.limits.max_chunks == 0 {
        return Err(EtlError::InvalidOptions(
            "chunk limits must be greater than zero".into(),
        ));
    }
    if options.limits.max_input_bytes == 0
        || options.limits.max_archive_entries == 0
        || options.limits.max_archive_bytes == 0
    {
        return Err(EtlError::InvalidOptions(
            "all resource limits must be greater than zero".into(),
        ));
    }
    Ok(())
}

fn decode(
    format: DocumentFormat,
    path: &Path,
    bytes: &[u8],
    options: &ExtractOptions,
) -> Result<(String, Vec<ExtractionWarning>), EtlError> {
    let warnings = Vec::new();
    let text = match format {
        DocumentFormat::Txt | DocumentFormat::Markdown => decode_utf8(bytes)?
            .trim_start_matches('\u{feff}')
            .to_owned(),
        DocumentFormat::Tex => strip_latex(decode_utf8(bytes)?.trim_start_matches('\u{feff}')),
        DocumentFormat::Html => strip_html(decode_utf8(bytes)?),
        DocumentFormat::Doc => extract_doc(path, bytes, options.limits.max_input_bytes)?,
        DocumentFormat::Docx => extract_docx(bytes, options)?,
        DocumentFormat::Epub => extract_epub(bytes, options)?,
        DocumentFormat::Pdf => extract_pdf(path, bytes)?,
    };
    Ok((text, warnings))
}

fn decode_utf8(bytes: &[u8]) -> Result<&str, EtlError> {
    std::str::from_utf8(bytes).map_err(|e| EtlError::InvalidUtf8(e.to_string()))
}

fn extract_pdf(_path: &Path, bytes: &[u8]) -> Result<String, EtlError> {
    pdf_inspector::process_pdf_mem(bytes)
        .map_err(|e| EtlError::Parse {
            format: "pdf".into(),
            message: e.to_string(),
        })
        .and_then(|r| {
            r.markdown.ok_or_else(|| EtlError::NoText {
                format: "pdf".into(),
            })
        })
}

fn extract_epub(bytes: &[u8], options: &ExtractOptions) -> Result<String, EtlError> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| EtlError::Parse {
            format: "epub".into(),
            message: e.to_string(),
        })?;
    if archive.len() > options.limits.max_archive_entries {
        return Err(EtlError::InputLimit {
            limit: LimitKind::MaxArchiveEntries,
            actual: archive.len() as u64,
        });
    }
    let mut total = 0u64;
    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| EtlError::Parse {
            format: "epub".into(),
            message: e.to_string(),
        })?;
        total = total.saturating_add(file.size());
        if total > options.limits.max_archive_bytes {
            return Err(EtlError::InputLimit {
                limit: LimitKind::MaxArchiveBytes,
                actual: total,
            });
        }
        let name = file
            .name()
            .map_err(|e| EtlError::Parse {
                format: "epub".into(),
                message: e.to_string(),
            })?
            .to_ascii_lowercase();
        if name.ends_with(".xhtml")
            || name.ends_with(".html")
            || name.ends_with(".htm")
            || name.ends_with(".opf")
            || name == "meta-inf/container.xml"
        {
            let mut content = Vec::new();
            file.read_to_end(&mut content)
                .map_err(|e| EtlError::Parse {
                    format: "epub".into(),
                    message: e.to_string(),
                })?;
            files.insert(name, content);
        }
    }
    let container = files
        .get("meta-inf/container.xml")
        .and_then(|bytes| std::str::from_utf8(bytes).ok());
    let opf_path = container.and_then(|xml| {
        regex::Regex::new(r#"full-path\s*=\s*["']([^"']+)["']"#)
            .ok()?
            .captures(xml)?
            .get(1)
            .map(|m| m.as_str().to_owned())
    });
    let Some(opf_path) = opf_path else {
        let mut fallback = files
            .into_iter()
            .filter(|(name, _)| {
                name.ends_with(".xhtml") || name.ends_with(".html") || name.ends_with(".htm")
            })
            .collect::<Vec<_>>();
        fallback.sort_by(|a, b| a.0.cmp(&b.0));
        return Ok(fallback
            .into_iter()
            .filter_map(|(_, bytes)| std::str::from_utf8(&bytes).ok().map(strip_html))
            .collect::<Vec<_>>()
            .join("\n\n"));
    };
    let opf_key = opf_path.to_ascii_lowercase();
    let Some(opf) = files
        .get(&opf_key)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
    else {
        return Err(EtlError::Parse {
            format: "epub".into(),
            message: "OPF package listed by container is missing".into(),
        });
    };
    let item_re = regex::Regex::new(r"(?is)<item\b[^>]*>").expect("static EPUB item pattern");
    let attr = |tag: &str, name: &str| {
        regex::Regex::new(&format!(r#"(?i)\b{name}\s*=\s*["']([^"']+)["']"#))
            .expect("static EPUB attribute pattern")
            .captures(tag)
            .and_then(|c| c.get(1).map(|m| m.as_str().to_owned()))
    };
    let opf_dir = opf_key.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
    let mut manifest = HashMap::new();
    for item in item_re.find_iter(opf) {
        let tag = item.as_str();
        if let (Some(id), Some(href)) = (attr(tag, "id"), attr(tag, "href")) {
            manifest.insert(id, join_zip_path(opf_dir, &href));
        }
    }
    let spine_re = regex::Regex::new(r#"(?i)<itemref\b[^>]*\bidref\s*=\s*["']([^"']+)["']"#)
        .expect("static EPUB spine pattern");
    let mut parts = Vec::new();
    for capture in spine_re.captures_iter(opf) {
        if let Some(path) = capture.get(1).and_then(|id| manifest.get(id.as_str())) {
            if let Some(content) = files.get(path) {
                if let Ok(text) = std::str::from_utf8(content) {
                    parts.push(strip_html(text));
                }
            }
        }
    }
    Ok(parts.join("\n\n"))
}

fn extract_epub_metadata_from_bytes(bytes: &[u8]) -> CanonicalMetadata {
    let mut archive = match zip::ZipArchive::new(std::io::Cursor::new(bytes)) {
        Ok(a) => a,
        Err(_) => return CanonicalMetadata::from(PaperMeta::empty_with_title(String::new())),
    };
    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    for i in 0..archive.len() {
        let mut file = match archive.by_index(i) {
            Ok(f) => f,
            Err(_) => continue,
        };
        let name = match file.name() {
            Ok(name) => name.to_ascii_lowercase(),
            Err(_) => continue,
        };
        if name.ends_with(".opf") || name == "meta-inf/container.xml" {
            let mut content = Vec::new();
            if file.read_to_end(&mut content).is_ok() {
                files.insert(name, content);
            }
        }
    }
    let container = files
        .get("meta-inf/container.xml")
        .and_then(|b| std::str::from_utf8(b).ok());
    let opf_path = container.and_then(|xml| {
        regex::Regex::new(r#"full-path\s*=\s*["']([^"']+)["']"#)
            .ok()?
            .captures(xml)?
            .get(1)
            .map(|m| m.as_str().to_owned())
    });
    let Some(opf_path) = opf_path else {
        return CanonicalMetadata::from(PaperMeta::empty_with_title(String::new()));
    };
    let opf_key = opf_path.to_ascii_lowercase();
    let Some(opf) = files
        .get(&opf_key)
        .and_then(|b| std::str::from_utf8(b).ok())
    else {
        return CanonicalMetadata::from(PaperMeta::empty_with_title(String::new()));
    };
    extract_epub_metadata(opf)
}

/// Extract Dublin Core metadata from an EPUB OPF document.
pub fn extract_epub_metadata(opf: &str) -> CanonicalMetadata {
    let block_re = regex::Regex::new(r"(?s)<metadata[^>]*>(.*?)</metadata>");
    let block = match block_re.ok().and_then(|re| re.captures(opf)) {
        Some(cap) => cap.get(1).map(|m| m.as_str()).unwrap_or(opf),
        None => opf,
    };

    let tag_text = |tag: &str| -> Option<String> {
        let pattern = format!(
            r"(?s)<(?:\w+:)?{0}(?:\s[^>]*)?>(.*?)</(?:\w+:)?{0}>",
            regex::escape(tag)
        );
        regex::Regex::new(&pattern)
            .ok()?
            .captures(block)
            .and_then(|c| c.get(1))
            .map(|m| decode_entities(m.as_str().trim()))
            .filter(|s| !s.is_empty())
    };

    let tag_all = |tag: &str| -> Vec<String> {
        let pattern = format!(
            r"(?s)<(?:\w+:)?{0}(?:\s[^>]*)?>(.*?)</(?:\w+:)?{0}>",
            regex::escape(tag)
        );
        match regex::Regex::new(&pattern) {
            Ok(re) => re
                .captures_iter(block)
                .filter_map(|c| c.get(1))
                .map(|m| decode_entities(m.as_str().trim()))
                .filter(|s| !s.is_empty())
                .collect(),
            Err(_) => Vec::new(),
        }
    };

    let title = tag_text("title").unwrap_or_default();
    let creators = tag_all("creator");
    let publisher = tag_text("publisher");
    let language = tag_text("language").and_then(|l| normalize_language(&l));
    let identifiers = tag_all("identifier");
    let subjects = tag_all("subject");
    let description = tag_text("description");
    let rights = tag_text("rights");

    let date = tag_text("date").and_then(|raw_date| {
        let date_part = raw_date
            .split('T')
            .next()
            .unwrap_or(&raw_date)
            .trim()
            .to_string();
        let (y, m, d) = split_iso_date(&date_part);
        match (y, m, d) {
            (Some(yy), mm, dd) => Some(make_iso_date(Some(yy), mm, dd)),
            _ if !date_part.is_empty() => Some(date_part),
            _ => None,
        }
    });

    let doi = identifiers.iter().find_map(|id| {
        if id.contains("doi") || (id.contains("10.") && id.contains('/')) {
            find_doi(id).map(str::to_owned)
        } else {
            None
        }
    });

    let isbn = identifiers.iter().find_map(|id| {
        if id.to_lowercase().contains("isbn") {
            metadata::find_isbn(id)
        } else {
            None
        }
    });

    let mut p = PaperMeta::empty_with_title(title);
    if let Some(first) = creators.first().cloned() {
        p.authors = vec![first];
    }
    p.publisher = publisher;
    p.language = language;
    p.abstract_text = description;
    p.rights = rights;
    p.topics = subjects;
    p.doi = doi;
    p.isbn = isbn;
    p.date = date;

    let mut meta: CanonicalMetadata = p.into();
    meta.provenance.insert(
        "title".into(),
        FieldProvenance {
            source: "etl".into(),
            field: "epub_opf".into(),
        },
    );
    if !meta.authors.is_empty() {
        meta.provenance.insert(
            "authors".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "epub_opf".into(),
            },
        );
    }
    if meta.publisher.is_some() {
        meta.provenance.insert(
            "publisher".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "epub_opf".into(),
            },
        );
    }
    if meta.language.is_some() {
        meta.provenance.insert(
            "language".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "epub_opf".into(),
            },
        );
    }
    if meta.doi.is_some() {
        meta.provenance.insert(
            "doi".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "epub_opf".into(),
            },
        );
    }
    if meta.isbn.is_some() {
        meta.provenance.insert(
            "isbn".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "epub_opf".into(),
            },
        );
    }
    if meta.date.is_some() {
        meta.provenance.insert(
            "date".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "epub_opf".into(),
            },
        );
    }
    if meta.abstract_text.is_some() {
        meta.provenance.insert(
            "abstract_text".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "epub_opf".into(),
            },
        );
    }
    meta
}

/// Extract citation metadata from an HTML document.
pub fn extract_html_metadata(html: &str) -> CanonicalMetadata {
    extract_html_metadata_from_str(html)
}

fn extract_html_metadata_from_str(html: &str) -> CanonicalMetadata {
    let doc = Html::parse_document(html);

    let title = extract_html_title(&doc);
    let author = extract_html_meta(&doc, &["citation_author", "author", "DC.creator"]);
    let doi = extract_html_meta(&doc, &["citation_doi", "DC.Identifier", "doi"])
        .and_then(|d| find_doi(&d).map(str::to_owned).or(Some(d)));
    let abstract_text = extract_html_meta(
        &doc,
        &["citation_abstract", "description", "og:description"],
    );
    let language = extract_html_lang(&doc);
    let keywords = extract_html_keywords(&doc);

    let mut p = PaperMeta::empty_with_title(title);
    if let Some(a) = author {
        p.authors = vec![a];
    }
    p.doi = doi;
    p.abstract_text = abstract_text;
    p.language = language;
    p.topics = keywords;

    let mut meta: CanonicalMetadata = p.into();
    meta.provenance.insert(
        "title".into(),
        FieldProvenance {
            source: "etl".into(),
            field: "html_meta".into(),
        },
    );
    if !meta.authors.is_empty() {
        meta.provenance.insert(
            "authors".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "html_meta".into(),
            },
        );
    }
    if meta.doi.is_some() {
        meta.provenance.insert(
            "doi".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "html_meta".into(),
            },
        );
    }
    if meta.abstract_text.is_some() {
        meta.provenance.insert(
            "abstract_text".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "html_meta".into(),
            },
        );
    }
    if meta.language.is_some() {
        meta.provenance.insert(
            "language".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "html_meta".into(),
            },
        );
    }
    meta
}

fn extract_html_title(doc: &Html) -> String {
    if let Ok(sel) = Selector::parse("title") {
        if let Some(el) = doc.select(&sel).next() {
            let t: String = el.text().collect();
            let t = t.trim().to_string();
            if !t.is_empty() {
                return t;
            }
        }
    }
    extract_html_meta(doc, &["og:title", "citation_title"]).unwrap_or_default()
}

fn extract_html_meta(doc: &Html, names: &[&str]) -> Option<String> {
    if let Ok(sel) = Selector::parse("meta") {
        for el in doc.select(&sel) {
            let name = el
                .value()
                .attr("name")
                .or_else(|| el.value().attr("property"))
                .unwrap_or("");
            for &n in names {
                if name.eq_ignore_ascii_case(n) {
                    if let Some(content) = el.value().attr("content") {
                        let c = content.trim().to_string();
                        if !c.is_empty() {
                            return Some(c);
                        }
                    }
                }
            }
        }
    }
    None
}

fn extract_html_lang(doc: &Html) -> Option<String> {
    if let Ok(sel) = Selector::parse("html") {
        if let Some(el) = doc.select(&sel).next() {
            if let Some(lang) = el.value().attr("lang") {
                let normalized = normalize_language(lang);
                if normalized.is_some() {
                    return normalized;
                }
            }
        }
    }
    extract_html_meta(doc, &["DC.Language", "language"]).and_then(|l| normalize_language(&l))
}

fn extract_html_keywords(doc: &Html) -> Vec<String> {
    if let Some(kw) = extract_html_meta(doc, &["citation_keywords", "keywords"]) {
        kw.split([',', ';', '|'])
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .collect()
    } else {
        Vec::new()
    }
}

fn join_zip_path(base: &str, href: &str) -> String {
    let href = href.split(['#', '?']).next().unwrap_or(href);
    let href = percent_decode_ascii(href);
    let mut parts = Vec::new();
    let joined = format!("{base}/{href}");
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            value => parts.push(value),
        }
    }
    parts.join("/").to_ascii_lowercase()
}

fn percent_decode_ascii(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut output = String::with_capacity(value.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                output.push(char::from_u32(high * 16 + low).unwrap_or('\u{fffd}'));
                index += 3;
                continue;
            }
        }
        output.push(bytes[index] as char);
        index += 1;
    }
    output
}

fn extract_docx(bytes: &[u8], options: &ExtractOptions) -> Result<String, EtlError> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| EtlError::Parse {
            format: "docx".into(),
            message: e.to_string(),
        })?;
    if archive.len() > options.limits.max_archive_entries {
        return Err(EtlError::InputLimit {
            limit: LimitKind::MaxArchiveEntries,
            actual: archive.len() as u64,
        });
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let file = archive.by_index(i).map_err(|e| EtlError::Parse {
            format: "docx".into(),
            message: e.to_string(),
        })?;
        total = total.saturating_add(file.size());
        if total > options.limits.max_archive_bytes {
            return Err(EtlError::InputLimit {
                limit: LimitKind::MaxArchiveBytes,
                actual: total,
            });
        }
    }
    let mut f = archive
        .by_name("word/document.xml")
        .map_err(|e| EtlError::Parse {
            format: "docx".into(),
            message: e.to_string(),
        })?;
    let mut xml = String::new();
    f.read_to_string(&mut xml).map_err(|e| EtlError::Parse {
        format: "docx".into(),
        message: e.to_string(),
    })?;
    Ok(strip_markup(&xml))
}
fn strip_markup(input: &str) -> String {
    let paragraphs = regex::Regex::new(r"(?i)</(?:\w+:)?p>")
        .expect("static paragraph pattern")
        .replace_all(input, "\n");
    let text = regex::Regex::new(r"<[^>]+>")
        .expect("static pattern")
        .replace_all(&paragraphs, " ");
    let text = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    decode_entities(&text)
}
fn extract_doc(path: &Path, bytes: &[u8], max_output: u64) -> Result<String, EtlError> {
    let mut snapshot = tempfile::Builder::new()
        .suffix(".doc")
        .tempfile()
        .map_err(|source| EtlError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    std::io::Write::write_all(&mut snapshot, bytes).map_err(|source| EtlError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let antiword = std::env::var_os("NIB_ANTIWORD_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(if cfg!(windows) {
                "antiword.exe"
            } else {
                "antiword"
            })
        });
    let mut child = std::process::Command::new(antiword)
        .arg(snapshot.path())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                EtlError::DependencyUnavailable("antiword (required for .doc)".into())
            } else {
                EtlError::Io {
                    path: path.to_path_buf(),
                    source: error,
                }
            }
        })?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        if child
            .try_wait()
            .map_err(|source| EtlError::Io {
                path: path.to_path_buf(),
                source,
            })?
            .is_some()
        {
            break;
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(EtlError::Parse {
                format: "doc".into(),
                message: "antiword timed out after 30 seconds".into(),
            });
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let output = child.wait_with_output().map_err(|source| EtlError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if output.stdout.len() as u64 > max_output {
        return Err(EtlError::InputLimit {
            limit: LimitKind::MaxInputBytes,
            actual: output.stdout.len() as u64,
        });
    }
    if !output.status.success() {
        return Err(EtlError::Parse {
            format: "doc".into(),
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    String::from_utf8(output.stdout).map_err(|error| EtlError::InvalidUtf8(error.to_string()))
}

fn strip_latex(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for line in input.lines() {
        if line.trim_start().starts_with('%') {
            continue;
        }
        let mut command = false;
        for character in line.chars() {
            if command {
                if character.is_alphabetic() {
                    continue;
                }
                command = false;
                output.push(' ');
            }
            if character == '\\' {
                command = true;
            } else if matches!(character, '{' | '}' | '~') {
                output.push(' ');
            } else {
                output.push(character);
            }
        }
        output.push('\n');
    }
    output
}

fn strip_html(input: &str) -> String {
    let mut sanitized = input.to_owned();
    for tag in ["script", "style", "template", "noscript"] {
        let pattern = format!(r"(?is)<{tag}\b[^>]*>.*?</{tag}\s*>");
        sanitized = regex::Regex::new(&pattern)
            .expect("static HTML tag pattern")
            .replace_all(&sanitized, " ")
            .into_owned();
    }
    let document = Html::parse_document(&sanitized);
    let selector = Selector::parse("body").expect("static selector");
    let root = document.select(&selector).next();
    let text = root
        .map(|body| body.text().collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| document.root_element().text().collect::<Vec<_>>().join(" "));
    decode_entities(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn decode_entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn metadata(text: &str, format: DocumentFormat) -> CanonicalMetadata {
    let title = text
        .lines()
        .map(str::trim)
        .find(|x| !x.is_empty())
        .map(|x| x.trim_start_matches('#').trim().to_owned())
        .unwrap_or_default();
    let mut p = PaperMeta::empty_with_title(title);
    p.source_type = Some(
        match format {
            DocumentFormat::Txt => "text",
            DocumentFormat::Markdown => "markdown",
            DocumentFormat::Html => "html",
            DocumentFormat::Pdf => "pdf",
            DocumentFormat::Epub => "epub",
            DocumentFormat::Docx => "docx",
            DocumentFormat::Doc => "doc",
            DocumentFormat::Tex => "tex",
        }
        .into(),
    );
    p.abstract_text = None;
    p.doi = text
        .split_whitespace()
        .find_map(find_doi)
        .map(str::to_owned);
    let mut value: CanonicalMetadata = p.into();
    value.provenance.insert(
        "source_type".into(),
        FieldProvenance {
            source: "etl".into(),
            field: "format".into(),
        },
    );
    if value.doi.is_some() {
        value.provenance.insert(
            "doi".into(),
            FieldProvenance {
                source: "etl".into(),
                field: "text".into(),
            },
        );
    }
    value
}
fn find_doi(token: &str) -> Option<&str> {
    let start = token.find("10.")?;
    let candidate = token[start..].trim_matches(|c: char| {
        matches!(
            c,
            '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | '.' | '"' | '\''
        )
    });
    (candidate.contains('/') && candidate.len() > 7).then_some(candidate)
}

fn chunk_text(
    text: &str,
    max: usize,
    overlap: usize,
    max_chunks: usize,
) -> Result<(Vec<ExtractedChunk>, Vec<SectionSummary>), EtlError> {
    let mut chunks = Vec::new();
    let mut sections = Vec::new();
    let mut section = Vec::<String>::new();
    let mut buf = String::new();
    let flush = |buf: &mut String,
                 section: &Vec<String>,
                 chunks: &mut Vec<ExtractedChunk>|
     -> Result<(), EtlError> {
        if buf.trim().is_empty() {
            return Ok(());
        }
        let text = std::mem::take(buf);
        if overlap > 0 {
            let chars: Vec<char> = text.chars().collect();
            if chars.len() > overlap {
                buf.extend(chars[chars.len() - overlap..].iter());
            }
        }
        chunks.push(ExtractedChunk {
            ordinal: chunks.len() as u64,
            text,
            section: section.clone(),
            kind: ChunkKind::Paragraph,
        });
        if chunks.len() > max_chunks {
            return Err(EtlError::InputLimit {
                limit: LimitKind::MaxChunks,
                actual: chunks.len() as u64,
            });
        }
        Ok(())
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let heading_level = line
            .chars()
            .take_while(|character| *character == '#')
            .count();
        if heading_level > 0 {
            let h = line[heading_level..].trim();
            if h.is_empty() {
                continue;
            }
            flush(&mut buf, &section, &mut chunks)?;
            buf.clear();
            section.truncate(heading_level.saturating_sub(1));
            section.push(h.to_owned());
            sections.push(SectionSummary {
                path: section.clone(),
                char_count: 0,
            });
            continue;
        }
        let mut rest = line;
        while rest.chars().count() > max {
            let piece: String = rest.chars().take(max).collect();
            let piece_len = piece.len();
            if !buf.is_empty() {
                flush(&mut buf, &section, &mut chunks)?;
            }
            chunks.push(ExtractedChunk {
                ordinal: chunks.len() as u64,
                text: piece,
                section: section.clone(),
                kind: ChunkKind::Paragraph,
            });
            if chunks.len() > max_chunks {
                return Err(EtlError::InputLimit {
                    limit: LimitKind::MaxChunks,
                    actual: chunks.len() as u64,
                });
            }
            rest = &rest[piece_len..];
        }
        if !buf.is_empty() && buf.chars().count() + 1 + rest.chars().count() > max {
            flush(&mut buf, &section, &mut chunks)?;
        }
        if !buf.is_empty() {
            buf.push(' ');
        }
        buf.push_str(rest);
    }
    flush(&mut buf, &section, &mut chunks)?;
    for chunk in &chunks {
        if let Some(summary) = sections
            .iter_mut()
            .find(|summary| summary.path == chunk.section)
        {
            summary.char_count = summary
                .char_count
                .saturating_add(chunk.text.chars().count());
        }
    }
    Ok((chunks, sections))
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ── Markdown → DocumentTree parser ────────────────────────────────────

struct RawSection {
    number: Option<String>,
    title: String,
    level: u32,
    blocks: Vec<tree::Block>,
}

fn parse_markdown_to_tree(markdown: &str) -> tree::DocumentTree {
    let raw = parse_raw_sections(markdown);
    let sections = build_section_tree(&raw, 0, 0).1;
    tree::DocumentTree { sections }
}

fn parse_raw_sections(markdown: &str) -> Vec<RawSection> {
    let heading_re = regex::Regex::new(r"^(#{1,6})\s+(.*)").unwrap();
    let ordered_list_re = regex::Regex::new(r"^\s*\d+[.)]\s+").unwrap();
    let list_re = regex::Regex::new(r"^\s*[-*]\s+").unwrap();
    let table_sep_re = regex::Regex::new(r"^\s*\|[\s\-:|]+\|\s*$").unwrap();
    let table_row_re = regex::Regex::new(r"^\s*\|").unwrap();

    let mut raw: Vec<RawSection> = Vec::new();
    let lines: Vec<&str> = markdown.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];

        if let Some(caps) = heading_re.captures(line) {
            let level = caps.get(1).unwrap().as_str().len() as u32;
            let heading_text = caps.get(2).unwrap().as_str().trim().to_string();
            let (number, title) = split_heading_number(&heading_text);
            raw.push(RawSection {
                number,
                title,
                level,
                blocks: Vec::new(),
            });
            i += 1;
            continue;
        }

        if raw.is_empty() {
            raw.push(RawSection {
                number: None,
                title: "Front matter".to_string(),
                level: 1,
                blocks: Vec::new(),
            });
        }

        let mut paragraphs: Vec<String> = Vec::new();
        let mut list_items: Vec<String> = Vec::new();
        let mut table_rows: Vec<Vec<String>> = Vec::new();
        let mut in_table = false;
        let mut in_code_block = false;
        let mut code_block_text = String::new();

        while i < lines.len() {
            let cl = lines[i];

            if cl.trim_start().starts_with("```") {
                if in_code_block {
                    paragraphs.push(code_block_text.trim().to_string());
                    code_block_text.clear();
                    in_code_block = false;
                    i += 1;
                    continue;
                }
                in_code_block = true;
                i += 1;
                continue;
            }

            if in_code_block {
                if !code_block_text.is_empty() {
                    code_block_text.push('\n');
                }
                code_block_text.push_str(cl);
                i += 1;
                continue;
            }

            if heading_re.is_match(cl) {
                break;
            }

            let trimmed = cl.trim();
            if trimmed.is_empty() || trimmed == "---" || trimmed == "***" || trimmed == "___" {
                if !paragraphs.is_empty() || !list_items.is_empty() || in_table {
                    i += 1;
                    break;
                }
                i += 1;
                continue;
            }

            if table_row_re.is_match(cl) {
                if table_sep_re.is_match(cl) {
                    in_table = true;
                    i += 1;
                    continue;
                }
                let cells: Vec<String> = cl
                    .split('|')
                    .skip(1)
                    .take_while(|s| *s != "|")
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !cells.is_empty() {
                    in_table = true;
                    table_rows.push(cells);
                }
                i += 1;
                continue;
            }

            if in_table {
                break;
            }

            if let Some(m) = list_re.find(trimmed) {
                if !paragraphs.is_empty() {
                    break;
                }
                list_items.push(trimmed[m.end()..].trim().to_string());
                i += 1;
                continue;
            }
            if let Some(m) = ordered_list_re.find(trimmed) {
                if !paragraphs.is_empty() {
                    break;
                }
                list_items.push(trimmed[m.end()..].trim().to_string());
                i += 1;
                continue;
            }

            if !list_items.is_empty() {
                break;
            }

            paragraphs.push(cl.to_string());
            i += 1;
        }

        if let Some(last) = raw.last_mut() {
            if !table_rows.is_empty() {
                last.blocks.push(tree::Block::Table(tree::Table {
                    rows: table_rows,
                    caption: None,
                }));
            } else if !list_items.is_empty() {
                last.blocks.push(tree::Block::List(list_items));
            } else {
                let text = if paragraphs.len() == 1 {
                    paragraphs[0].clone()
                } else {
                    paragraphs.join("\n\n")
                };
                if !text.trim().is_empty() {
                    last.blocks.push(tree::Block::Paragraph(text));
                }
            }
        }
    }

    raw
}

fn build_section_tree(
    raw: &[RawSection],
    start: usize,
    parent_level: u32,
) -> (usize, Vec<tree::Section>) {
    let mut sections = Vec::new();
    let mut i = start;
    while i < raw.len() {
        let rs = &raw[i];
        if rs.level <= parent_level {
            break;
        }
        let (consumed, children) = build_section_tree(raw, i + 1, rs.level);
        sections.push(tree::Section {
            number: rs.number.clone(),
            title: rs.title.clone(),
            level: rs.level,
            page: 1,
            blocks: rs.blocks.clone(),
            children,
        });
        i = consumed;
    }
    (i, sections)
}

fn split_heading_number(text: &str) -> (Option<String>, String) {
    let re = regex::Regex::new(r"^(\d+(?:\.\d+)*)[\.\s]+(.+)$").unwrap();
    if let Some(caps) = re.captures(text) {
        let num = caps.get(1).unwrap().as_str().to_string();
        let title = caps.get(2).unwrap().as_str().trim().to_string();
        (Some(num), title)
    } else {
        (None, text.to_string())
    }
}

fn build_section_summaries(tree: &tree::DocumentTree) -> Vec<SectionSummary> {
    tree.sections
        .iter()
        .map(|s| {
            let text = s.heading_label();
            SectionSummary {
                path: vec![s.title.clone()],
                char_count: text.len(),
            }
        })
        .collect()
}

fn normalize_language(code: &str) -> Option<String> {
    let t = code.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    if t.len() == 2 && t.chars().all(|c| c.is_ascii_alphabetic()) {
        return Some(t);
    }
    let mapped = match t.as_str() {
        "eng" => "en",
        "fre" | "fra" => "fr",
        "ger" | "deu" => "de",
        "spa" => "es",
        "ita" => "it",
        "por" => "pt",
        "rus" => "ru",
        "jpn" => "ja",
        "chi" | "zho" => "zh",
        "dut" | "nld" => "nl",
        "swe" => "sv",
        "pol" => "pl",
        "kor" => "ko",
        "ara" => "ar",
        "hin" => "hi",
        "tur" => "tr",
        "dan" => "da",
        "nor" => "no",
        "fin" => "fi",
        "gre" | "ell" => "el",
        "heb" => "he",
        "cze" | "ces" => "cs",
        "hun" => "hu",
        "ukr" => "uk",
        other => other,
    };
    Some(mapped.to_string())
}

fn split_iso_date(date: &str) -> (Option<i32>, Option<u32>, Option<u32>) {
    let trimmed = date.trim();
    if trimmed.is_empty() {
        return (None, None, None);
    }
    let parts: Vec<&str> = trimmed.split(['-', '/']).collect();
    let year = parts
        .first()
        .and_then(|y| y.chars().take(4).collect::<String>().parse::<i32>().ok());
    let month = parts.get(1).and_then(|m| month_from_name(m));
    let day = parts
        .get(2)
        .and_then(|d| d.trim().parse::<u32>().ok())
        .filter(|d| (1..=31).contains(d));
    (year, month, day)
}

fn make_iso_date(year: Option<i32>, month: Option<u32>, day: Option<u32>) -> String {
    match year {
        Some(y) => match (month, day) {
            (Some(m), Some(d)) => format!("{:04}-{:02}-{:02}", y, m, d),
            (Some(m), None) => format!("{:04}-{:02}", y, m),
            _ => format!("{:04}", y),
        },
        None => String::new(),
    }
}

fn month_from_name(s: &str) -> Option<u32> {
    let t = s.trim().to_lowercase();
    if let Ok(n) = t.parse::<u32>() {
        return if (1..=12).contains(&n) { Some(n) } else { None };
    }
    const NAMES: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    for (i, name) in NAMES.iter().enumerate() {
        if t.as_str() == *name || t == name[..3] {
            return Some(i as u32 + 1);
        }
    }
    None
}

#[cfg(feature = "grpc")]
pub mod grpc;

#[cfg(test)]
mod tests {
    use super::*;

    // ── detect_format / is_supported ──────────────────────────────────────

    #[test]
    fn detect_format_known_extensions() {
        assert_eq!(detect_format("file.txt"), Some(DocumentFormat::Txt));
        assert_eq!(detect_format("file.text"), Some(DocumentFormat::Txt));
        assert_eq!(detect_format("file.md"), Some(DocumentFormat::Markdown));
        assert_eq!(
            detect_format("file.markdown"),
            Some(DocumentFormat::Markdown)
        );
        assert_eq!(detect_format("file.html"), Some(DocumentFormat::Html));
        assert_eq!(detect_format("file.htm"), Some(DocumentFormat::Html));
        assert_eq!(detect_format("file.pdf"), Some(DocumentFormat::Pdf));
        assert_eq!(detect_format("file.epub"), Some(DocumentFormat::Epub));
        assert_eq!(detect_format("file.docx"), Some(DocumentFormat::Docx));
        assert_eq!(detect_format("file.doc"), Some(DocumentFormat::Doc));
        assert_eq!(detect_format("file.tex"), Some(DocumentFormat::Tex));
        assert_eq!(detect_format("file.latex"), Some(DocumentFormat::Tex));
    }

    #[test]
    fn detect_format_unknown_extensions() {
        assert_eq!(detect_format("file.xyz"), None);
        assert_eq!(detect_format("file"), None);
        assert_eq!(detect_format(""), None);
    }

    #[test]
    fn detect_format_is_case_insensitive() {
        assert_eq!(detect_format("file.PDF"), Some(DocumentFormat::Pdf));
        assert_eq!(detect_format("file.TXT"), Some(DocumentFormat::Txt));
        assert_eq!(detect_format("file.MD"), Some(DocumentFormat::Markdown));
    }

    #[test]
    fn is_supported_works() {
        assert!(is_supported("paper.pdf"));
        assert!(is_supported("paper.docx"));
        assert!(!is_supported("paper.bin"));
    }

    // ── validate_options ──────────────────────────────────────────────────

    #[test]
    fn validate_options_rejects_empty_extractor_version() {
        let opts = ExtractOptions {
            extractor_version: "".into(),
            ..Default::default()
        };
        assert!(matches!(
            validate_options(&opts),
            Err(EtlError::InvalidOptions(_))
        ));
    }

    #[test]
    fn validate_options_rejects_zero_limits() {
        let mut opts = ExtractOptions::default();
        opts.limits.max_chunk_chars = 0;
        assert!(matches!(
            validate_options(&opts),
            Err(EtlError::InvalidOptions(_))
        ));
        opts.limits.max_chunk_chars = 100;
        opts.limits.max_chunks = 0;
        assert!(matches!(
            validate_options(&opts),
            Err(EtlError::InvalidOptions(_))
        ));
        opts.limits.max_chunks = 100;
        opts.limits.max_input_bytes = 0;
        assert!(matches!(
            validate_options(&opts),
            Err(EtlError::InvalidOptions(_))
        ));
    }

    #[test]
    fn validate_options_accepts_valid() {
        assert!(validate_options(&ExtractOptions::default()).is_ok());
    }

    // ── sha256_hex ────────────────────────────────────────────────────────

    #[test]
    fn sha256_hex_empty() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn sha256_hex_known() {
        assert_eq!(
            sha256_hex(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    // ── find_doi ──────────────────────────────────────────────────────────

    #[test]
    fn find_doi_valid() {
        assert_eq!(find_doi("10.1000/example"), Some("10.1000/example"));
        assert_eq!(find_doi("doi:10.1000/example.1"), Some("10.1000/example.1"));
        assert_eq!(
            find_doi("https://doi.org/10.1000/example"),
            Some("10.1000/example")
        );
    }

    #[test]
    fn find_doi_strips_punctuation() {
        assert_eq!(find_doi("(10.1000/example.)"), Some("10.1000/example"));
        assert_eq!(find_doi("[10.1000/example];"), Some("10.1000/example"));
    }

    #[test]
    fn find_doi_too_short() {
        assert_eq!(find_doi("10.0/a"), None);
    }

    #[test]
    fn find_doi_no_slash() {
        assert_eq!(find_doi("10.1000example"), None);
    }

    #[test]
    fn find_doi_no_match() {
        assert_eq!(find_doi("not a doi"), None);
        assert_eq!(find_doi(""), None);
    }

    // ── decode_entities ───────────────────────────────────────────────────

    #[test]
    fn decode_entities_works() {
        assert_eq!(decode_entities("A &amp; B"), "A & B");
        assert_eq!(decode_entities("&lt;tag&gt;"), "<tag>");
        assert_eq!(decode_entities("&quot;hello&quot;"), "\"hello\"");
        assert_eq!(decode_entities("&#39;tis"), "'tis");
        assert_eq!(decode_entities("no entities"), "no entities");
    }

    // ── strip_latex ───────────────────────────────────────────────────────

    #[test]
    fn strip_latex_removes_commands() {
        let input = r"\section{Title}
\emph{emphasized} text
\begin{equation}
E = mc^2
\end{equation}";
        let result = strip_latex(input);
        assert!(result.contains("Title"));
        assert!(result.contains("emphasized"));
        assert!(result.contains("text"));
        assert!(result.contains("E"));
        assert!(result.contains("mc"));
        assert!(!result.contains(r"\section"));
        assert!(!result.contains(r"\emph"));
    }

    #[test]
    fn strip_latex_removes_comments() {
        let input = "Visible\n% hidden\nAlso visible";
        let result = strip_latex(input);
        assert!(result.contains("Visible"));
        assert!(result.contains("Also visible"));
        assert!(!result.contains("hidden"));
    }

    #[test]
    fn strip_latex_handles_braces_and_tilde() {
        let input = r"text {with} braces ~ and";
        let result = strip_latex(input);
        assert!(!result.contains('{'));
        assert!(!result.contains('}'));
        assert!(!result.contains('~'));
    }

    // ── strip_html ────────────────────────────────────────────────────────

    #[test]
    fn strip_html_removes_tags() {
        let result = strip_html("<p>Hello <b>world</b></p>");
        assert_eq!(result.trim(), "Hello world");
    }

    #[test]
    fn strip_html_removes_script_and_style() {
        let result = strip_html(
            "<html><script>alert('x')</script><style>.c{}</style><body>content</body></html>",
        );
        assert!(result.contains("content"));
        assert!(!result.contains("alert"));
        assert!(!result.contains(".c"));
    }

    #[test]
    fn strip_html_decodes_entities() {
        let result = strip_html("<p>A &amp; B &lt; C</p>");
        assert!(result.contains("A & B < C"));
    }

    #[test]
    fn strip_html_empty_body() {
        let result = strip_html("<html></html>");
        assert_eq!(result.trim(), "");
    }

    // ── strip_markup ───────────────────────────────────────────────────────

    #[test]
    fn strip_markup_works() {
        let input = "<w:p><w:r><w:t>Hello</w:t></w:r></w:p><w:p><w:r><w:t>World</w:t></w:r></w:p>";
        let result = strip_markup(input);
        assert_eq!(result, "Hello\nWorld");
    }

    #[test]
    fn strip_markup_decodes_entities() {
        let input = "<w:p><w:r><w:t>A &amp; B</w:t></w:r></w:p>";
        let result = strip_markup(input);
        assert_eq!(result.trim(), "A & B");
    }

    // ── percent_decode_ascii ───────────────────────────────────────────────

    #[test]
    fn percent_decode_ascii_works() {
        assert_eq!(percent_decode_ascii("hello"), "hello");
        assert_eq!(percent_decode_ascii("hello%20world"), "hello world");
        assert_eq!(percent_decode_ascii("%41%42%43"), "ABC");
    }

    #[test]
    fn percent_decode_ascii_invalid_ignored() {
        let result = percent_decode_ascii("%XX%GG");
        assert_eq!(result, "%XX%GG");
    }

    // ── join_zip_path ──────────────────────────────────────────────────────

    #[test]
    fn join_zip_path_absolute() {
        assert_eq!(join_zip_path("OPS", "chapter.xhtml"), "ops/chapter.xhtml");
    }

    #[test]
    fn join_zip_path_relative() {
        assert_eq!(
            join_zip_path("OPS/sub", "../chapter.xhtml"),
            "ops/chapter.xhtml"
        );
    }

    #[test]
    fn join_zip_path_strips_fragment() {
        assert_eq!(
            join_zip_path("OPS", "chapter.xhtml#section1"),
            "ops/chapter.xhtml"
        );
    }

    #[test]
    fn join_zip_path_strips_query() {
        assert_eq!(
            join_zip_path("OPS", "chapter.xhtml?q=1"),
            "ops/chapter.xhtml"
        );
    }

    #[test]
    fn join_zip_path_empty_base() {
        assert_eq!(join_zip_path("", "file.xhtml"), "file.xhtml");
    }

    // ── chunk_text ─────────────────────────────────────────────────────────

    #[test]
    fn chunk_text_empty_input() {
        let (chunks, sections) = chunk_text("", 100, 0, 1000).unwrap();
        assert!(chunks.is_empty());
        assert!(sections.is_empty());
    }

    #[test]
    fn chunk_text_heading_creates_section() {
        let (chunks, sections) = chunk_text("# Title\n\nBody text", 100, 0, 1000).unwrap();
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].path, vec!["Title"]);
        assert!(chunks.iter().any(|c| c.text.contains("Body text")));
    }

    #[test]
    fn chunk_text_nested_headings() {
        let input = "# A\n\n## B\n\n### C\n\nContent";
        let (_, sections) = chunk_text(input, 100, 0, 1000).unwrap();
        assert_eq!(sections.len(), 3);
        assert_eq!(sections[0].path, vec!["A"]);
        assert_eq!(sections[1].path, vec!["A", "B"]);
        assert_eq!(sections[2].path, vec!["A", "B", "C"]);
    }

    #[test]
    fn chunk_text_sibling_headings() {
        let input = "# A\n\n## B1\n\n## B2\n\nContent";
        let (_, sections) = chunk_text(input, 100, 0, 1000).unwrap();
        assert_eq!(sections.len(), 3);
        assert_eq!(sections[1].path, vec!["A", "B1"]);
        assert_eq!(sections[2].path, vec!["A", "B2"]);
    }

    #[test]
    fn chunk_text_heading_without_text_skipped() {
        let (chunks, sections) = chunk_text("#   \n\nBody", 100, 0, 1000).unwrap();
        assert!(sections.is_empty());
        assert!(!chunks.is_empty());
    }

    #[test]
    fn chunk_text_long_line_split() {
        let input = "x".repeat(500);
        let (chunks, _) = chunk_text(&input, 100, 0, 1000).unwrap();
        assert!(chunks.len() >= 5);
        assert!(chunks.iter().all(|c| c.text.chars().count() <= 100));
    }

    #[test]
    fn chunk_text_max_chunks_exceeded() {
        let input = (0..5)
            .map(|i| format!("Line {i} {}", "x".repeat(200)))
            .collect::<Vec<_>>()
            .join("\n");
        let result = chunk_text(&input, 100, 0, 2);
        assert!(matches!(
            result,
            Err(EtlError::InputLimit {
                limit: LimitKind::MaxChunks,
                ..
            })
        ));
    }

    #[test]
    fn chunk_text_section_char_count() {
        let input = "# Sec\n\nHello world\n\n## Sub\n\nMore text";
        let (_, sections) = chunk_text(input, 100, 0, 1000).unwrap();
        assert_eq!(sections.len(), 2);
        assert!(sections[0].char_count > 0);
        assert!(sections[1].char_count > 0);
    }

    #[test]
    fn chunk_text_accumulates_paragraphs() {
        let input = "First paragraph.\n\nSecond paragraph.";
        let (chunks, _) = chunk_text(input, 100, 0, 1000).unwrap();
        assert_eq!(chunks.len(), 1);
        assert!(chunks[0].text.contains("First paragraph."));
        assert!(chunks[0].text.contains("Second paragraph."));
    }

    #[test]
    fn chunk_text_overflow_flushes_before_long_line() {
        let input = "Short.\n".to_string() + &"x".repeat(200);
        let (chunks, _) = chunk_text(&input, 100, 0, 1000).unwrap();
        assert!(chunks.len() >= 2);
        assert!(chunks[0].text.contains("Short"));
    }

    #[test]
    fn chunk_text_overlap_preserves_tail() {
        let input = "A\n\nB\n\nC\n\nD\n\nE";
        let (chunks, _) = chunk_text(input, 3, 2, 1000).unwrap();
        assert!(chunks.len() > 1);
        for pair in chunks.windows(2) {
            let prev = &pair[0].text;
            let next = &pair[1].text;
            let prev_chars: Vec<char> = prev.chars().collect();
            let overlap_len = prev_chars.len().min(2);
            let expected_overlap: String = prev_chars[prev_chars.len() - overlap_len..]
                .iter()
                .collect();
            if !expected_overlap.is_empty() {
                assert!(
                    next.contains(&expected_overlap),
                    "chunk {} should contain tail '{}' of chunk {}",
                    pair[1].ordinal,
                    expected_overlap,
                    pair[0].ordinal
                );
            }
        }
    }

    // ── metadata ───────────────────────────────────────────────────────────

    #[test]
    fn metadata_extracts_title_from_first_line() {
        let meta = metadata("Title here\n\nBody", DocumentFormat::Txt);
        assert_eq!(meta.title, "Title here");
    }

    #[test]
    fn metadata_strips_markdown_heading() {
        let meta = metadata("# Title\n\nBody", DocumentFormat::Markdown);
        assert_eq!(meta.title, "Title");
    }

    #[test]
    fn metadata_empty_title_when_no_content() {
        let meta = metadata("", DocumentFormat::Txt);
        assert_eq!(meta.title, "");
    }

    #[test]
    fn metadata_sets_source_type_from_format() {
        let meta = metadata("Title", DocumentFormat::Pdf);
        assert_eq!(meta.source_type.as_deref(), Some("pdf"));
        let meta = metadata("Title", DocumentFormat::Html);
        assert_eq!(meta.source_type.as_deref(), Some("html"));
    }

    #[test]
    fn metadata_finds_doi_in_text() {
        let meta = metadata("Paper\n\nDOI: 10.1000/example.1", DocumentFormat::Txt);
        assert_eq!(meta.doi.as_deref(), Some("10.1000/example.1"));
    }

    #[test]
    fn metadata_provenance_includes_source_type() {
        let meta = metadata("Title", DocumentFormat::Txt);
        assert!(meta.provenance.contains_key("source_type"));
    }

    // ── decode_utf8 ───────────────────────────────────────────────────────

    #[test]
    fn decode_utf8_valid() {
        assert_eq!(decode_utf8(b"hello").unwrap(), "hello");
    }

    #[test]
    fn decode_utf8_invalid() {
        assert!(decode_utf8(b"\xff\xfe").is_err());
    }

    // ── extract_bytes edge cases ───────────────────────────────────────────

    #[test]
    fn extract_bytes_empty_input_returns_no_text() {
        let result = extract_bytes("empty.txt", b"", &ExtractOptions::default());
        assert!(matches!(result, Err(EtlError::NoText { .. })));
    }

    #[test]
    fn extract_bytes_whitespace_only_returns_no_text() {
        let result = extract_bytes("empty.txt", b"   \n  \t  ", &ExtractOptions::default());
        assert!(matches!(result, Err(EtlError::NoText { .. })));
    }

    #[test]
    fn extract_bytes_exceeds_input_limit() {
        let mut opts = ExtractOptions::default();
        opts.limits.max_input_bytes = 5;
        let result = extract_bytes("paper.txt", b"hello world", &opts);
        assert!(matches!(
            result,
            Err(EtlError::InputLimit {
                limit: LimitKind::MaxInputBytes,
                ..
            })
        ));
    }

    #[test]
    fn extract_bytes_unsupported_format() {
        let result = extract_bytes("paper.bin", b"data", &ExtractOptions::default());
        assert!(matches!(result, Err(EtlError::UnsupportedFormat(_))));
    }

    #[test]
    fn extract_bytes_txt_with_bom() {
        let result = extract_bytes(
            "paper.txt",
            b"\xef\xbb\xbfTitle\n\nBody",
            &ExtractOptions::default(),
        )
        .unwrap();
        assert_eq!(result.metadata.title, "Title");
    }

    #[test]
    fn extract_bytes_markdown_with_doi() {
        let result = extract_bytes(
            "paper.md",
            b"# Paper\n\nDOI: 10.1000/example.1\n\nAbstract here.",
            &ExtractOptions::default(),
        )
        .unwrap();
        assert_eq!(result.metadata.doi.as_deref(), Some("10.1000/example.1"));
        assert_eq!(result.source.format, DocumentFormat::Markdown);
    }

    // ── extract_epub ───────────────────────────────────────────────────────

    #[test]
    fn extract_epub_with_valid_opf() {
        let opf_content = r#"<?xml version="1.0"?>
<package>
  <manifest>
    <item id="ch1" href="chapter.xhtml"/>
  </manifest>
  <spine>
    <itemref idref="ch1"/>
  </spine>
</package>"#;
        let container = r#"<?xml version="1.0"?>
<container>
  <rootfiles>
    <rootfile full-path="OPS/package.opf"/>
  </rootfiles>
</container>"#;
        let chapter = "<html><body><p>EPUB content.</p></body></html>";

        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(&mut cursor);
        writer
            .start_file(
                "META-INF/container.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, container.as_bytes()).unwrap();
        writer
            .start_file("OPS/package.opf", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut writer, opf_content.as_bytes()).unwrap();
        writer
            .start_file(
                "OPS/chapter.xhtml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, chapter.as_bytes()).unwrap();
        writer.finish().unwrap();

        let bytes = cursor.into_inner();
        let result = extract_bytes("book.epub", &bytes, &ExtractOptions::default()).unwrap();
        assert!(result
            .chunks
            .iter()
            .any(|c| c.text.contains("EPUB content")));
    }

    #[test]
    fn extract_epub_missing_opf_falls_back() {
        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(&mut cursor);
        writer
            .start_file(
                "OPS/chapter1.xhtml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, b"<html><body><p>First</p></body></html>").unwrap();
        writer
            .start_file(
                "OPS/chapter2.xhtml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, b"<html><body><p>Second</p></body></html>").unwrap();
        writer.finish().unwrap();

        let bytes = cursor.into_inner();
        let result = extract_bytes("book.epub", &bytes, &ExtractOptions::default()).unwrap();
        let text: String = result.chunks.iter().map(|c| c.text.as_str()).collect();
        assert!(text.contains("First"));
        assert!(text.contains("Second"));
    }

    #[test]
    fn extract_epub_archive_entry_limit() {
        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(&mut cursor);
        for i in 0..5 {
            writer
                .start_file(
                    format!("file{i}.xhtml"),
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            std::io::Write::write_all(&mut writer, b"<p>text</p>").unwrap();
        }
        writer.finish().unwrap();

        let mut opts = ExtractOptions::default();
        opts.limits.max_archive_entries = 3;
        let result = extract_bytes("book.epub", &cursor.into_inner(), &opts);
        assert!(matches!(
            result,
            Err(EtlError::InputLimit {
                limit: LimitKind::MaxArchiveEntries,
                ..
            })
        ));
    }

    // ── extract_docx ───────────────────────────────────────────────────────

    #[test]
    fn extract_docx_valid() {
        let xml = br#"<?xml version="1.0"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>Hello DOCX</w:t></w:r></w:p>
    <w:p><w:r><w:t>Second paragraph</w:t></w:r></w:p>
  </w:body>
</w:document>"#;
        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(&mut cursor);
        writer
            .start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, xml).unwrap();
        writer.finish().unwrap();

        let result = extract_bytes(
            "paper.docx",
            &cursor.into_inner(),
            &ExtractOptions::default(),
        )
        .unwrap();
        assert!(result.chunks.iter().any(|c| c.text.contains("Hello DOCX")));
        assert!(result
            .chunks
            .iter()
            .any(|c| c.text.contains("Second paragraph")));
    }

    #[test]
    fn extract_docx_missing_document_xml() {
        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(&mut cursor);
        writer
            .start_file(
                "word/something.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, b"<x/>").unwrap();
        writer.finish().unwrap();

        let result = extract_bytes(
            "paper.docx",
            &cursor.into_inner(),
            &ExtractOptions::default(),
        );
        assert!(matches!(result, Err(EtlError::Parse { .. })));
    }

    // ── extract_pdf ────────────────────────────────────────────────────────

    #[test]
    fn extract_pdf_invalid_content() {
        let result = extract_bytes("paper.pdf", b"not a pdf", &ExtractOptions::default());
        assert!(matches!(
            result,
            Err(EtlError::Parse { .. }) | Err(EtlError::NoText { .. })
        ));
    }

    // ── extract_path ───────────────────────────────────────────────────────

    #[test]
    fn extract_path_nonexistent_file() {
        let result = extract_path(
            "/tmp/nonexistent-arty-test-file.pdf",
            &ExtractOptions::default(),
        );
        assert!(matches!(result, Err(EtlError::Io { .. })));
    }

    #[test]
    fn extract_path_with_name_uses_original_extension() {
        let dir = std::env::temp_dir().join(format!("nib-etl-name-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let source = dir.join("content-addressed-blob");
        std::fs::write(&source, "a plain text document").unwrap();

        let result =
            extract_path_with_name(&source, "nested/original.txt", &ExtractOptions::default());
        let _ = std::fs::remove_dir_all(&dir);

        assert!(
            result.is_ok(),
            "original extension should select text extraction: {result:?}"
        );
    }

    #[test]
    fn extract_path_exceeds_limit_before_read() {
        let dir = std::env::temp_dir().join(format!("arty-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("large.txt");
        std::fs::write(&path, "x".repeat(100)).unwrap();
        let mut opts = ExtractOptions::default();
        opts.limits.max_input_bytes = 10;
        let result = extract_path(&path, &opts);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(matches!(
            result,
            Err(EtlError::InputLimit {
                limit: LimitKind::MaxInputBytes,
                ..
            })
        ));
    }

    // ── DocumentFormat helpers ─────────────────────────────────────────────

    #[test]
    fn document_format_extension() {
        assert_eq!(DocumentFormat::Txt.extension(), "txt");
        assert_eq!(DocumentFormat::Pdf.extension(), "pdf");
        assert_eq!(DocumentFormat::Html.extension(), "html");
        assert_eq!(DocumentFormat::Epub.extension(), "epub");
    }

    #[test]
    fn chunk_kind_as_str() {
        assert_eq!(ChunkKind::Paragraph.as_str(), "paragraph");
        assert_eq!(ChunkKind::ListItem.as_str(), "list_item");
        assert_eq!(ChunkKind::TableRow.as_str(), "table_row");
        assert_eq!(ChunkKind::TocEntry.as_str(), "toc_entry");
    }

    #[test]
    fn warning_code_as_str() {
        assert_eq!(
            WarningCode::ScannedOrEmptyText.as_str(),
            "SCANNED_OR_EMPTY_TEXT"
        );
        assert_eq!(
            WarningCode::UnsupportedConstruct.as_str(),
            "UNSUPPORTED_CONSTRUCT"
        );
    }

    // ── EPUB metadata extraction ──────────────────────────────────────────

    #[test]
    fn extract_epub_metadata_from_opf() {
        let opf = r#"<?xml version="1.0"?>
        <package xmlns="http://www.idpf.org/2007/opf" version="3.0">
          <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
            <dc:title id="title">Structure and Interpretation of Computer Programs</dc:title>
            <dc:creator>Harold Abelson</dc:creator>
            <dc:creator>Gerald Jay Sussman</dc:creator>
            <dc:publisher>MIT Press</dc:publisher>
            <dc:date>2024-03-15T00:00:00Z</dc:date>
            <dc:language>en</dc:language>
            <dc:identifier>urn:isbn:9780262510875</dc:identifier>
            <dc:identifier>10.1234/sicp</dc:identifier>
            <dc:subject>Computer programming</dc:subject>
            <dc:description>A classic text.</dc:description>
            <dc:rights>MIT</dc:rights>
          </metadata>
          <manifest><item id="c1" href="chapter1.xhtml"/></manifest>
          <spine><itemref idref="c1"/></spine>
        </package>"#;
        let meta = extract_epub_metadata(opf);
        assert_eq!(
            meta.title,
            "Structure and Interpretation of Computer Programs"
        );
        assert_eq!(meta.authors, vec!["Harold Abelson"]);
        assert_eq!(meta.publisher.as_deref(), Some("MIT Press"));
        assert_eq!(meta.date.as_deref(), Some("2024-03-15"));
        assert_eq!(meta.language.as_deref(), Some("en"));
        assert_eq!(meta.isbn.as_deref(), Some("9780262510875"));
        assert_eq!(meta.doi.as_deref(), Some("10.1234/sicp"));
        assert!(meta.topics.contains(&"Computer programming".to_string()));
        assert_eq!(meta.abstract_text.as_deref(), Some("A classic text."));
        assert_eq!(meta.rights.as_deref(), Some("MIT"));
    }

    // ── HTML metadata extraction ──────────────────────────────────────────

    #[test]
    fn extract_html_metadata_from_document() {
        let html = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <title>Test Paper Title</title>
  <meta name="citation_author" content="John Smith">
  <meta name="citation_doi" content="10.1234/test.567">
  <meta name="citation_abstract" content="This is an abstract.">
  <meta name="keywords" content="rust, parsing, test">
</head>
<body><p>Hello world.</p></body>
</html>"#;
        let meta = extract_html_metadata(html);
        assert_eq!(meta.title, "Test Paper Title");
        assert_eq!(meta.authors, vec!["John Smith"]);
        assert_eq!(meta.doi.as_deref(), Some("10.1234/test.567"));
        assert_eq!(meta.abstract_text.as_deref(), Some("This is an abstract."));
        assert_eq!(meta.language.as_deref(), Some("en"));
        assert!(meta.topics.contains(&"rust".to_string()));
    }

    // ── Markdown → DocumentTree ───────────────────────────────────────────

    #[test]
    fn parse_markdown_to_tree_empty() {
        let tree = parse_markdown_to_tree("");
        assert!(tree.sections.is_empty());
    }

    #[test]
    fn parse_markdown_to_tree_simple_headings() {
        let md = "# Introduction\n\nHello world.\n\n## 2.1 Background\n\nSome context.\n\n# Conclusion\n\nDone.";
        let tree = parse_markdown_to_tree(md);
        assert_eq!(tree.sections.len(), 2);
        assert_eq!(tree.sections[0].title, "Introduction");
        assert_eq!(tree.sections[0].level, 1);
        assert_eq!(tree.sections[0].children.len(), 1);
        assert_eq!(tree.sections[0].children[0].title, "Background");
        assert_eq!(tree.sections[1].title, "Conclusion");
    }

    #[test]
    fn split_heading_number_works() {
        let (n, t) = split_heading_number("1 Introduction");
        assert_eq!(n, Some("1".to_string()));
        assert_eq!(t, "Introduction");

        let (n, t) = split_heading_number("2.1 Background");
        assert_eq!(n, Some("2.1".to_string()));
        assert_eq!(t, "Background");

        let (n, t) = split_heading_number("Abstract");
        assert_eq!(n, None);
        assert_eq!(t, "Abstract");
    }

    // ── PDF scanned text warning ───────────────────────────────────────────

    #[test]
    fn pdf_without_alphanumeric_emits_warning() {
        let result = extract_bytes("paper.pdf", b"not a real pdf", &ExtractOptions::default());
        match result {
            Ok(doc) => {
                assert!(doc
                    .warnings
                    .iter()
                    .any(|w| w.code == WarningCode::ScannedOrEmptyText));
            }
            Err(EtlError::Parse { .. }) | Err(EtlError::NoText { .. }) => {}
            Err(other) => panic!("unexpected error: {other}"),
        }
    }

    // ── Schema-valid metadata for Go-compatible inline content ────────────

    #[test]
    fn txt_metadata_json_validates_against_v1_schema() {
        let result = extract_bytes(
            "paper.txt",
            b"Title here\n\nDOI: 10.1000/example.1\n\nBody text.",
            &ExtractOptions::default(),
        )
        .unwrap();
        let json = serde_json::to_value(&result.metadata).unwrap();
        assert!(crate::metadata::validate_against_v1_schema(&json).is_ok());
        assert_eq!(result.metadata.schema_version, 1);
    }

    #[test]
    fn html_metadata_json_validates_against_v1_schema() {
        let html = r#"<!DOCTYPE html>
<html lang="en">
<head>
  <title>HTML Paper</title>
  <meta name="citation_author" content="Jane Doe">
  <meta name="citation_doi" content="10.1234/html.1">
</head>
<body><p>Body.</p></body>
</html>"#;
        let result =
            extract_bytes("paper.html", html.as_bytes(), &ExtractOptions::default()).unwrap();
        let json = serde_json::to_value(&result.metadata).unwrap();
        assert!(crate::metadata::validate_against_v1_schema(&json).is_ok());
        assert_eq!(result.metadata.title, "HTML Paper");
    }

    #[test]
    fn epub_metadata_json_validates_against_v1_schema() {
        let opf = r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>EPUB Book</dc:title>
    <dc:creator>Jane Doe</dc:creator>
    <dc:language>en</dc:language>
    <dc:identifier>urn:isbn:9780306406157</dc:identifier>
  </metadata>
  <manifest><item id="c1" href="chapter.xhtml"/></manifest>
  <spine><itemref idref="c1"/></spine>
</package>"#;
        let container = r#"<?xml version="1.0"?>
<container><rootfiles><rootfile full-path="OPS/package.opf"/></rootfiles></container>"#;
        let chapter = "<html><body><p>EPUB content.</p></body></html>";

        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(&mut cursor);
        writer
            .start_file(
                "META-INF/container.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, container.as_bytes()).unwrap();
        writer
            .start_file("OPS/package.opf", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut writer, opf.as_bytes()).unwrap();
        writer
            .start_file(
                "OPS/chapter.xhtml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, chapter.as_bytes()).unwrap();
        writer.finish().unwrap();

        let result = extract_bytes(
            "book.epub",
            &cursor.into_inner(),
            &ExtractOptions::default(),
        )
        .unwrap();
        let json = serde_json::to_value(&result.metadata).unwrap();
        assert!(crate::metadata::validate_against_v1_schema(&json).is_ok());
        assert_eq!(result.metadata.title, "EPUB Book");
    }

    #[test]
    fn pdf_metadata_json_validates_against_v1_schema() {
        let result = extract_bytes("paper.pdf", b"not a real pdf", &ExtractOptions::default());
        match result {
            Ok(doc) => {
                let json = serde_json::to_value(&doc.metadata).unwrap();
                assert!(crate::metadata::validate_against_v1_schema(&json).is_ok());
            }
            Err(EtlError::Parse { .. }) | Err(EtlError::NoText { .. }) => {}
            Err(other) => panic!("unexpected error: {other}"),
        }
    }

    // ── Integration with all PDFs from bib/ corpus ─────────────────────────

    #[test]
    fn all_pdfs_in_bib_corpus_are_extracted() {
        let corpus_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("bib"));
        let Some(corpus_dir) = corpus_dir else {
            eprintln!("bib/ directory not found; skipping corpus test");
            return;
        };
        if !corpus_dir.exists() {
            eprintln!("bib/ directory not found; skipping corpus test");
            return;
        }
        let entries: Vec<_> = match std::fs::read_dir(&corpus_dir) {
            Ok(iter) => iter.filter_map(|e| e.ok()).collect(),
            Err(_) => {
                eprintln!("cannot read bib/ directory; skipping corpus test");
                return;
            }
        };
        let pdfs: Vec<_> = entries
            .iter()
            .filter(|e| {
                e.path()
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("pdf"))
                    .unwrap_or(false)
            })
            .collect();
        if pdfs.is_empty() {
            eprintln!("no PDFs found in bib/; skipping corpus test");
            return;
        }
        let mut failures = Vec::new();
        for entry in &pdfs {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let result = extract_path(&path, &ExtractOptions::default());
            match result {
                Ok(doc) => {
                    assert_eq!(
                        doc.schema_version, ETL_SCHEMA_VERSION,
                        "{name}: schema_version mismatch"
                    );
                    assert_eq!(
                        doc.source.format,
                        DocumentFormat::Pdf,
                        "{name}: format should be Pdf"
                    );
                    assert!(doc.source.byte_len > 0, "{name}: byte_len should be > 0");
                    assert_eq!(
                        doc.sha256.len(),
                        64,
                        "{name}: sha256 should be 64 hex chars"
                    );
                    if doc.chunks.is_empty() {
                        failures.push(format!("{name}: no chunks produced"));
                    } else if !doc.chunks.iter().any(|c| !c.text.trim().is_empty()) {
                        failures.push(format!("{name}: all chunks are empty/whitespace"));
                    }
                    if doc.metadata.title.is_empty() {
                        failures.push(format!("{name}: title is empty"));
                    }
                }
                Err(EtlError::DependencyUnavailable(_)) => {
                    eprintln!("mutool not available; skipping all corpus tests");
                    return;
                }
                Err(e) => {
                    failures.push(format!("{name}: {e}"));
                }
            }
        }
        if !failures.is_empty() {
            panic!(
                "{} of {} PDF(s) had issues:\n  {}",
                failures.len(),
                pdfs.len(),
                failures.join("\n  ")
            );
        }
    }
}
