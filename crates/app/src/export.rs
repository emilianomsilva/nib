use nib_codec::{
    cite_abnt, cite_apa, cite_chicago, cite_mla, render_bibtex, render_bibtex_with_attachments,
    render_csl_json_collection, render_ris, BibtexAttachment,
};
use nib_etl::metadata::CanonicalMetadata;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::attachments::{self, Attachment};
use crate::error::AppError;
use crate::library::get_item;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRequest {
    pub format: String,
    pub item_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub format: String,
    pub content: String,
    pub items_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CiteRequest {
    pub item_id: i64,
    pub style: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CiteResult {
    pub style: String,
    pub citation: String,
}

pub fn export_items(
    conn: &Connection,
    attachment_dir: &Path,
    req: ExportRequest,
) -> Result<ExportResult, AppError> {
    let mut metadata_list: Vec<(i64, CanonicalMetadata)> = Vec::new();

    let ids = if req.item_ids.is_empty() {
        let mut stmt =
            conn.prepare("SELECT id FROM library_items WHERE trashed_at IS NULL ORDER BY id ASC")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        let mut all = Vec::new();
        for r in rows {
            all.push(r?);
        }
        all
    } else {
        req.item_ids
    };

    for id in &ids {
        if let Some(item) = get_item(conn, *id)? {
            let meta = if let Some(c_json) = &item.canonical_json {
                serde_json::from_str::<CanonicalMetadata>(c_json)
                    .unwrap_or_else(|_| crate::library::canonical_from_item(&item))
            } else {
                crate::library::canonical_from_item(&item)
            };
            metadata_list.push((*id, meta));
        }
    }

    let format_lower = req.format.to_ascii_lowercase();
    let mut warnings = Vec::new();
    let content = match format_lower.as_str() {
        "bibtex" | "bib" => {
            let rendered: Vec<String> = metadata_list
                .iter()
                .map(|(_, meta)| render_bibtex(meta, None))
                .collect();
            rendered.join("\n\n")
        }
        "ris" => {
            let rendered: Vec<String> = metadata_list
                .iter()
                .map(|(_, meta)| render_ris(meta))
                .collect();
            rendered.join("\n\n")
        }
        "csl" | "csljson" | "csl-json" | "json" => {
            let metadata: Vec<CanonicalMetadata> =
                metadata_list.iter().map(|(_, meta)| meta.clone()).collect();
            render_csl_json_collection(&metadata).to_string()
        }
        "zotero-bibtex" => {
            let rendered: Vec<String> = metadata_list
                .iter()
                .map(|(item_id, meta)| {
                    let (attachments, item_warnings) =
                        zotero_attachments(conn, attachment_dir, *item_id)?;
                    warnings.extend(item_warnings);
                    Ok(render_bibtex_with_attachments(meta, None, &attachments))
                })
                .collect::<Result<_, AppError>>()?;
            rendered.join("\n\n")
        }
        _ => {
            return Err(AppError::InvalidInput(format!(
                "unsupported export format: {}",
                req.format
            )))
        }
    };

    Ok(ExportResult {
        format: req.format,
        content,
        items_count: metadata_list.len(),
        warnings,
    })
}

fn zotero_attachments(
    conn: &Connection,
    attachment_dir: &Path,
    item_id: i64,
) -> Result<(Vec<BibtexAttachment>, Vec<String>), AppError> {
    let mut linked = Vec::new();
    let mut warnings = Vec::new();

    for attachment in attachments::list_attachments(conn, item_id)? {
        let title = Path::new(&attachment.path)
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("Attachment")
            .to_string();
        let mime_type = attachment
            .mime_type
            .clone()
            .or_else(|| attachments::detect_mime_type(&attachment.path))
            .unwrap_or_else(|| "application/octet-stream".to_string());

        match resolve_attachment_path(conn, attachment_dir, &attachment) {
            Ok(path) => {
                let absolute_path = path.canonicalize().unwrap_or(path);
                linked.push(BibtexAttachment {
                    title,
                    path: absolute_path.to_string_lossy().into_owned(),
                    mime_type,
                });
            }
            Err(error) => warnings.push(format!(
                "item {item_id}: {error}; attachment omitted from Zotero export"
            )),
        }
    }

    Ok((linked, warnings))
}

fn resolve_attachment_path(
    conn: &Connection,
    attachment_dir: &Path,
    attachment: &Attachment,
) -> Result<PathBuf, AppError> {
    let path = if attachments::get_attachment(conn, attachment.id)?.is_some() {
        attachments::attachment_file_path(conn, attachment_dir, attachment.id)?.0
    } else {
        PathBuf::from(&attachment.path)
    };

    if !path.exists() {
        return Err(AppError::NotFound(format!(
            "attachment file {:?} not found on disk",
            path
        )));
    }

    Ok(path)
}

pub fn cite_item(conn: &Connection, req: CiteRequest) -> Result<CiteResult, AppError> {
    let item = get_item(conn, req.item_id)?
        .ok_or_else(|| AppError::NotFound(format!("item {}", req.item_id)))?;

    let meta = if let Some(c_json) = &item.canonical_json {
        serde_json::from_str::<CanonicalMetadata>(c_json)
            .unwrap_or_else(|_| crate::library::canonical_from_item(&item))
    } else {
        crate::library::canonical_from_item(&item)
    };

    let style_lower = req.style.to_ascii_lowercase();
    let citation = match style_lower.as_str() {
        "apa" => cite_apa(&meta),
        "mla" => cite_mla(&meta),
        "chicago" => cite_chicago(&meta),
        "abnt" => cite_abnt(&meta),
        _ => {
            return Err(AppError::InvalidInput(format!(
                "unsupported citation style: {}",
                req.style
            )))
        }
    };

    Ok(CiteResult {
        style: req.style,
        citation,
    })
}
