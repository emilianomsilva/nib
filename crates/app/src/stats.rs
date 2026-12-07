use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeCount {
    pub document_type: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatCount {
    pub format: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsResult {
    pub total_items: usize,
    pub total_documents: usize,
    pub total_chunks: usize,
    pub chunked_items: usize,
    pub pending_items: usize,
    pub failed_items: usize,
    pub metadata_only_items: usize,
    pub by_type: Vec<TypeCount>,
    pub by_format: Vec<FormatCount>,
    pub earliest_indexed: Option<String>,
    pub latest_indexed: Option<String>,
}

pub fn get_stats(conn: &Connection) -> Result<StatsResult, AppError> {
    let total_items: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM library_items WHERE trashed_at IS NULL",
            [],
            |r| r.get::<_, i64>(0).map(|n| n as usize),
        )
        .unwrap_or(0);

    let total_documents: usize = conn
        .query_row("SELECT COUNT(*) FROM documents", [], |r| {
            r.get::<_, i64>(0).map(|n| n as usize)
        })
        .unwrap_or(0);

    let total_chunks: usize = conn
        .query_row("SELECT COUNT(*) FROM chunks", [], |r| {
            r.get::<_, i64>(0).map(|n| n as usize)
        })
        .unwrap_or(0);

    let chunked_items: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM document_processing WHERE chunk_status = 'chunked'",
            [],
            |r| r.get::<_, i64>(0).map(|n| n as usize),
        )
        .unwrap_or(0);

    let pending_items: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM document_processing WHERE chunk_status = 'pending'",
            [],
            |r| r.get::<_, i64>(0).map(|n| n as usize),
        )
        .unwrap_or(0);

    let failed_items: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM document_processing WHERE chunk_status = 'failed'",
            [],
            |r| r.get::<_, i64>(0).map(|n| n as usize),
        )
        .unwrap_or(0);

    // Items that have no processing record or are marked pending
    let metadata_only_items = total_items.saturating_sub(chunked_items);

    // By document type
    let mut by_type = Vec::new();
    let mut type_stmt = conn.prepare(
        "SELECT COALESCE(document_type, 'other'), COUNT(*) FROM library_items WHERE trashed_at IS NULL GROUP BY document_type ORDER BY COUNT(*) DESC"
    )?;
    let type_rows = type_stmt.query_map([], |r| {
        Ok(TypeCount {
            document_type: r.get(0)?,
            count: r.get::<_, i64>(1)? as usize,
        })
    })?;
    for row in type_rows {
        by_type.push(row?);
    }

    // By file extension / format from original_path or current_path
    let mut by_format = Vec::new();
    let mut format_stmt = conn.prepare(
        r#"
        SELECT
            CASE
                WHEN LOWER(original_path) LIKE '%.pdf' THEN 'pdf'
                WHEN LOWER(original_path) LIKE '%.epub' THEN 'epub'
                WHEN LOWER(original_path) LIKE '%.docx' OR LOWER(original_path) LIKE '%.doc' THEN 'docx/doc'
                WHEN LOWER(original_path) LIKE '%.html' OR LOWER(original_path) LIKE '%.htm' THEN 'html'
                WHEN LOWER(original_path) LIKE '%.md' OR LOWER(original_path) LIKE '%.markdown' THEN 'markdown'
                WHEN LOWER(original_path) LIKE '%.txt' OR LOWER(original_path) LIKE '%.text' THEN 'text'
                WHEN LOWER(original_path) LIKE '%.tex' OR LOWER(original_path) LIKE '%.latex' THEN 'latex'
                WHEN LOWER(original_path) LIKE '%.bib' OR LOWER(original_path) LIKE '%.bibtex' THEN 'bibtex'
                WHEN LOWER(original_path) LIKE '%.ris' THEN 'ris'
                WHEN LOWER(original_path) LIKE '%.json' THEN 'json/csl'
                ELSE 'other'
            END AS file_format,
            COUNT(*)
        FROM documents
        GROUP BY file_format
        ORDER BY COUNT(*) DESC
        "#
    )?;
    let format_rows = format_stmt.query_map([], |r| {
        Ok(FormatCount {
            format: r.get(0)?,
            count: r.get::<_, i64>(1)? as usize,
        })
    })?;
    for row in format_rows {
        by_format.push(row?);
    }

    let (earliest_indexed, latest_indexed): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT MIN(created_at), MAX(created_at) FROM library_items WHERE trashed_at IS NULL",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap_or((None, None));

    Ok(StatsResult {
        total_items,
        total_documents,
        total_chunks,
        chunked_items,
        pending_items,
        failed_items,
        metadata_only_items,
        by_type,
        by_format,
        earliest_indexed,
        latest_indexed,
    })
}
