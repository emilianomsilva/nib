use std::path::{Path, PathBuf};

use nib_codec::{detect_format, parse_bibtex_with_attachments, parse_document};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::attachments;
use crate::error::AppError;
use crate::library::{create_item_with_canonical, LibraryItemInput};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportDiagnostic {
    pub record: usize,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportRequest {
    pub format: String,
    pub records: Vec<LibraryItemInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportContentRequest {
    pub format: String,
    pub content: Vec<u8>,
    #[serde(default)]
    pub source_path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportResult {
    pub imported_count: usize,
    pub errors: Vec<String>,
    pub diagnostics: Vec<ImportDiagnostic>,
}

pub fn import_content(
    conn: &mut Connection,
    req: ImportContentRequest,
) -> Result<ImportResult, AppError> {
    let content_str = String::from_utf8(req.content)
        .map_err(|e| AppError::InvalidInput(format!("input is not valid UTF-8: {e}")))?;

    let format_str = if req.format.is_empty() {
        "auto"
    } else {
        &req.format
    };

    let format_lower = format_str.to_ascii_lowercase();
    let parse_result = if matches!(format_lower.as_str(), "bibtex" | "biblatex" | "bib")
        || (format_lower == "auto" && detect_format(&content_str) == Some("bibtex"))
    {
        parse_bibtex_with_attachments(&content_str).map(|records| {
            records
                .into_iter()
                .map(|record| (record.metadata, record.attachments))
                .collect::<Vec<_>>()
        })
    } else {
        parse_document(format_str, &content_str).map(|records| {
            records
                .into_iter()
                .map(|metadata| (metadata, Vec::new()))
                .collect::<Vec<_>>()
        })
    };

    let parsed_records = match parse_result {
        Ok(docs) => docs,
        Err(e) => {
            return Ok(ImportResult {
                imported_count: 0,
                errors: vec![format!("failed parsing bibliographic content: {e}")],
                diagnostics: vec![ImportDiagnostic {
                    record: 0,
                    code: "PARSE_ERROR".to_string(),
                    message: e.to_string(),
                }],
            });
        }
    };

    let mut result = ImportResult::default();

    for (i, (meta, file_attachments)) in parsed_records.into_iter().enumerate() {
        let input = LibraryItemInput {
            title: meta.title.clone(),
            authors: meta.authors.clone(),
            year: meta.year,
            doi: meta.doi.clone(),
            isbn: meta.isbn.clone(),
            arxiv_id: meta.arxiv_id.clone(),
            pmid: meta.pmid.clone(),
            pmcid: meta.pmcid.clone(),
            abstract_text: meta.abstract_text.clone(),
            journal: meta.journal.clone(),
            volume: meta.volume.clone(),
            issue: meta.issue.clone(),
            pages: meta.pages.clone(),
            publisher: meta.publisher.clone(),
            url: meta.url.clone(),
            document_type: meta.source_type.clone(),
            ..Default::default()
        };

        if input.title.trim().is_empty() {
            result.diagnostics.push(ImportDiagnostic {
                record: i + 1,
                code: "EMPTY_TITLE".to_string(),
                message: "Record has no title; skipped".to_string(),
            });
            continue;
        }

        match create_item_with_canonical(conn, input, &meta) {
            Ok(item) => {
                result.imported_count += 1;
                for attachment in file_attachments {
                    let path =
                        resolve_attachment_path(&attachment.path, req.source_path.as_deref());
                    match std::fs::canonicalize(&path).and_then(|resolved| {
                        attachments::link_external_attachment(
                            conn,
                            item.id,
                            &resolved,
                            Some(&attachment.mime_type),
                        )
                        .map_err(|error| std::io::Error::other(error.to_string()))
                    }) {
                        Ok(_) => {}
                        Err(error) => result.diagnostics.push(ImportDiagnostic {
                            record: i + 1,
                            code: "ATTACHMENT_LINK_ERROR".to_string(),
                            message: format!("could not link attachment {:?}: {}", path, error),
                        }),
                    }
                }
            }
            Err(e) => {
                let err_msg = format!("record {} ({}): {}", i + 1, meta.title, e);
                result.errors.push(err_msg.clone());
                result.diagnostics.push(ImportDiagnostic {
                    record: i + 1,
                    code: "INSERT_ERROR".to_string(),
                    message: err_msg,
                });
            }
        }
    }

    Ok(result)
}

fn resolve_attachment_path(raw_path: &str, source_path: Option<&str>) -> PathBuf {
    let path = Path::new(raw_path);
    if path.is_absolute() {
        return path.to_path_buf();
    }

    source_path
        .and_then(|source| Path::new(source).parent())
        .map(|parent| parent.join(path))
        .unwrap_or_else(|| path.to_path_buf())
}

pub fn import_items(conn: &mut Connection, req: ImportRequest) -> Result<ImportResult, AppError> {
    let mut result = ImportResult::default();

    for (i, input) in req.records.into_iter().enumerate() {
        if input.title.trim().is_empty() {
            result
                .errors
                .push(format!("record {}: title is required", i + 1));
            continue;
        }

        match crate::library::create_item(conn, input) {
            Ok(_) => {
                result.imported_count += 1;
            }
            Err(e) => {
                result.errors.push(format!("record {}: {}", i + 1, e));
            }
        }
    }

    Ok(result)
}
