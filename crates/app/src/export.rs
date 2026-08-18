use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use toth_codec::{
    cite_abnt, cite_apa, cite_chicago, cite_mla, render_bibtex, render_csl_json_collection,
    render_ris,
};
use toth_etl::metadata::CanonicalMetadata;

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

pub fn export_items(conn: &Connection, req: ExportRequest) -> Result<ExportResult, AppError> {
    let mut metadata_list: Vec<CanonicalMetadata> = Vec::new();

    let ids = if req.item_ids.is_empty() {
        let mut stmt = conn.prepare("SELECT id FROM library_items ORDER BY id ASC")?;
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
            metadata_list.push(meta);
        }
    }

    let format_lower = req.format.to_ascii_lowercase();
    let content = match format_lower.as_str() {
        "bibtex" | "bib" => {
            let rendered: Vec<String> = metadata_list
                .iter()
                .map(|meta| render_bibtex(meta, None))
                .collect();
            rendered.join("\n\n")
        }
        "ris" => {
            let rendered: Vec<String> = metadata_list.iter().map(render_ris).collect();
            rendered.join("\n\n")
        }
        "csl" | "csljson" | "csl-json" | "json" => {
            render_csl_json_collection(&metadata_list).to_string()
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
    })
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
