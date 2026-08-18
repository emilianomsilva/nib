use std::fs;
use std::path::{Path, PathBuf};

use hex::encode as hex_encode;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use toth_etl::metadata::CanonicalMetadata;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilenameProposal {
    pub id: i64,
    pub external_file_id: i64,
    pub item_id: i64,
    pub role: String,
    pub current_name: String,
    pub current_path: String,
    pub proposed_name: String,
    pub proposed_path: String,
    pub metadata_source: String,
    pub metadata_fingerprint: String,
    pub expected_sha256: String,
    pub expected_size: i64,
    pub expected_path_version: i64,
    pub status: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FilenameProposalPreviewRequest {
    pub item_ids: Vec<i64>,
    pub scope: Option<String>,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilenameProposalPreview {
    pub proposals: Vec<FilenameProposal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilenameProposalApplyRequest {
    pub proposal_ids: Vec<i64>,
    pub confirm: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilenameProposalApplyResult {
    pub operation_id: String,
    pub applied: Vec<FilenameProposal>,
    pub conflicts: Vec<FilenameProposal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileOperationStatus {
    pub operation_id: String,
    pub phase: String,
    pub source_path: String,
    pub target_path: String,
}

pub fn get_file_operation(
    conn: &Connection,
    operation_id: &str,
) -> Result<Option<FileOperationStatus>, AppError> {
    conn.query_row(
        "SELECT operation_id, phase, source_path, target_path FROM file_operation_journal WHERE operation_id = ? ORDER BY id DESC LIMIT 1",
        params![operation_id],
        |row| {
            Ok(FileOperationStatus {
                operation_id: row.get(0)?,
                phase: row.get(1)?,
                source_path: row.get(2)?,
                target_path: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(AppError::from)
}

fn map_proposal_row(row: &Row) -> Result<FilenameProposal, rusqlite::Error> {
    Ok(FilenameProposal {
        id: row.get(0)?,
        external_file_id: row.get(1)?,
        item_id: row.get(2)?,
        role: "document_source".to_string(),
        current_name: Path::new(&row.get::<_, String>(3)?)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string(),
        current_path: row.get(3)?,
        proposed_name: row.get(4)?,
        proposed_path: row.get(5)?,
        metadata_source: "canonical_json".to_string(),
        metadata_fingerprint: row.get(6)?,
        expected_sha256: row.get(7)?,
        expected_size: row.get(8)?,
        expected_path_version: row.get(9)?,
        status: row.get(10)?,
        reason: row.get(11)?,
    })
}

pub fn sanitize_filename(value: &str) -> String {
    let mut clean: String = value
        .chars()
        .map(|c| match c {
            '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\0' => '-',
            _ if c.is_control() => '-',
            _ => c,
        })
        .collect();

    clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    clean.trim_end_matches([' ', '.']).to_string()
}

pub fn family_name(author: &str) -> String {
    let trimmed = author.trim();
    if let Some(comma_pos) = trimmed.find(',') {
        sanitize_filename(&trimmed[..comma_pos])
    } else {
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if let Some(last) = parts.last() {
            sanitize_filename(last)
        } else {
            String::new()
        }
    }
}

pub fn proposed_filename(
    meta: Option<&CanonicalMetadata>,
    title: &str,
    authors: &[String],
    year: Option<i32>,
    current_path: &str,
) -> (String, String) {
    let clean_title = title.trim();
    if clean_title.is_empty() {
        return (String::new(), "unknown".to_string());
    }

    let mut parts = Vec::new();

    // Author component
    if !authors.is_empty() {
        let mut author_str = family_name(&authors[0]);
        if authors.len() > 1 {
            author_str.push_str(" et al.");
        }
        parts.push(author_str);
    }

    // Year component
    if let Some(y) = year {
        parts.push(format!("{y}"));
    } else if let Some(m) = meta {
        if let Some(y) = m.year {
            parts.push(format!("{y}"));
        }
    }

    // Title component
    parts.push(clean_title.to_string());

    let base = sanitize_filename(&parts.join(" - "));
    let ext = Path::new(current_path)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{s}"))
        .unwrap_or_else(|| ".pdf".to_string());

    let max_len = 240usize.saturating_sub(ext.len());
    let truncated_base = if base.len() > max_len {
        base[..max_len].trim_end_matches([' ', '.']).to_string()
    } else {
        base
    };

    let filename = format!("{truncated_base}{ext}");
    (filename, "canonical_json".to_string())
}

pub fn metadata_fingerprint(title: &str, authors: &[String], year: Option<i32>) -> String {
    let payload = serde_json::json!({
        "title": title,
        "authors": authors,
        "year": year,
    })
    .to_string();

    let mut hasher = Sha256::new();
    hasher.update(payload.as_bytes());
    hex_encode(hasher.finalize())
}

pub fn preview_filename_proposals(
    conn: &mut Connection,
    req: FilenameProposalPreviewRequest,
) -> Result<FilenameProposalPreview, AppError> {
    let limit_clamped = if req.limit == 0 {
        50
    } else {
        req.limit.min(500)
    };

    // Query external files
    let query_sql = if !req.item_ids.is_empty() {
        let placeholders: Vec<String> = req.item_ids.iter().map(|_| "?".to_string()).collect();
        format!(
            r#"SELECT ef.id, ef.document_id, ef.current_path, ef.sha256, ef.size, ef.path_version, li.id, li.title, li.authors_json, li.year
               FROM external_files ef
               JOIN documents d ON d.id = ef.document_id
               JOIN library_items li ON li.sha256 = d.sha256
               WHERE li.id IN ({}) AND ef.state = 'active'
               LIMIT ?;"#,
            placeholders.join(",")
        )
    } else {
        r#"SELECT ef.id, ef.document_id, ef.current_path, ef.sha256, ef.size, ef.path_version, li.id, li.title, li.authors_json, li.year
           FROM external_files ef
           JOIN documents d ON d.id = ef.document_id
           JOIN library_items li ON li.sha256 = d.sha256
           WHERE ef.state = 'active'
           LIMIT ?;"#.to_string()
    };

    let mut stmt = conn.prepare(&query_sql)?;
    let mut params_vec: Vec<rusqlite::types::Value> = Vec::new();
    for id in &req.item_ids {
        params_vec.push(rusqlite::types::Value::Integer(*id));
    }
    params_vec.push(rusqlite::types::Value::Integer(limit_clamped as i64));

    let rows = stmt.query_map(rusqlite::params_from_iter(params_vec), |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, i64>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, Option<String>>(8)?,
            r.get::<_, Option<i32>>(9)?,
        ))
    })?;

    let mut proposals = Vec::new();

    for r in rows {
        let (
            ef_id,
            _doc_id,
            current_path,
            sha256,
            size,
            path_version,
            item_id,
            title,
            authors_json,
            year,
        ) = r?;
        let authors: Vec<String> = authors_json
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();

        let (proposed_name, source) =
            proposed_filename(None, &title, &authors, year, &current_path);
        let cur_path = PathBuf::from(&current_path);
        let prop_path = cur_path
            .parent()
            .map(|p| p.join(&proposed_name))
            .unwrap_or_else(|| PathBuf::from(&proposed_name));

        let prop_path_str = prop_path.to_string_lossy().to_string();
        let fingerprint = metadata_fingerprint(&title, &authors, year);

        let status = if current_path == prop_path_str {
            "unchanged".to_string()
        } else if prop_path.exists() {
            "conflict".to_string()
        } else {
            "pending".to_string()
        };

        let reason = match status.as_str() {
            "unchanged" => "current filename already matches proposal".to_string(),
            "conflict" => "destination file already exists".to_string(),
            _ => "ready".to_string(),
        };

        // Insert or update proposal in filename_proposals
        conn.execute(
            r#"INSERT INTO filename_proposals (
                external_file_id, item_id, current_path, proposed_name, proposed_path,
                metadata_fingerprint, expected_sha256, expected_size, expected_path_version,
                status, reason
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(external_file_id, current_path, proposed_path, metadata_fingerprint) DO UPDATE SET
                status = excluded.status,
                reason = excluded.reason;"#,
            params![
                ef_id,
                item_id,
                current_path,
                proposed_name,
                prop_path_str,
                fingerprint,
                sha256,
                size,
                path_version,
                status,
                reason,
            ],
        )?;

        let prop_id = conn.last_insert_rowid();

        proposals.push(FilenameProposal {
            id: prop_id,
            external_file_id: ef_id,
            item_id,
            role: "document_source".to_string(),
            current_name: cur_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string(),
            current_path,
            proposed_name,
            proposed_path: prop_path_str,
            metadata_source: source,
            metadata_fingerprint: fingerprint,
            expected_sha256: sha256,
            expected_size: size,
            expected_path_version: path_version,
            status,
            reason,
        });
    }

    Ok(FilenameProposalPreview { proposals })
}

pub fn apply_filename_proposals(
    conn: &mut Connection,
    req: FilenameProposalApplyRequest,
) -> Result<FilenameProposalApplyResult, AppError> {
    if !req.confirm {
        return Err(AppError::ConfirmationRequired);
    }
    if req.proposal_ids.is_empty() {
        return Err(AppError::InvalidInput(
            "proposal_ids cannot be empty".to_string(),
        ));
    }

    let operation_id = format!(
        "op_{}",
        hex_encode(sha2::Sha256::digest(
            format!("{:?}", req.proposal_ids).as_bytes(),
        ))
    );
    let mut applied = Vec::new();
    let mut conflicts = Vec::new();

    for id in req.proposal_ids {
        let proposal = conn
            .query_row(
                r#"SELECT id, external_file_id, item_id, current_path, proposed_name, proposed_path,
                          metadata_fingerprint, expected_sha256, expected_size, expected_path_version,
                          status, reason
                   FROM filename_proposals WHERE id = ?"#,
                params![id],
                map_proposal_row,
            )
            .optional()?;

        let mut prop = match proposal {
            Some(p) => p,
            None => continue,
        };

        if prop.status != "pending" && prop.status != "ready" {
            conflicts.push(prop);
            continue;
        }

        let source = PathBuf::from(&prop.current_path);
        let target = PathBuf::from(&prop.proposed_path);

        if !source.exists() {
            prop.status = "missing".to_string();
            prop.reason = "source file does not exist on disk".to_string();
            conflicts.push(prop);
            continue;
        }

        if target.exists() {
            prop.status = "conflict".to_string();
            prop.reason = "target destination already exists".to_string();
            conflicts.push(prop);
            continue;
        }

        // Journal phase: prepared
        conn.execute(
            r#"INSERT INTO file_operation_journal (
                operation_id, kind, external_file_id, proposal_id, item_id,
                source_path, target_path, expected_sha256, expected_size, expected_path_version, phase
            ) VALUES (?, 'rename', ?, ?, ?, ?, ?, ?, ?, ?, 'prepared');"#,
            params![
                operation_id,
                prop.external_file_id,
                prop.id,
                prop.item_id,
                prop.current_path,
                prop.proposed_path,
                prop.expected_sha256,
                prop.expected_size,
                prop.expected_path_version,
            ],
        )?;

        // Filesystem operation
        if let Err(e) = fs::rename(&source, &target) {
            prop.status = "conflict".to_string();
            prop.reason = format!("filesystem rename failed: {e}");
            conflicts.push(prop);
            continue;
        }

        // Journal phase: db_committed
        let tx = conn.transaction()?;

        tx.execute(
            r#"UPDATE external_files SET
                current_path = ?,
                path_version = path_version + 1,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?;"#,
            params![prop.proposed_path, prop.external_file_id],
        )?;

        tx.execute(
            r#"UPDATE documents SET
                current_path = ?
            WHERE id = (SELECT document_id FROM external_files WHERE id = ?);"#,
            params![prop.proposed_path, prop.external_file_id],
        )?;

        tx.execute(
            r#"UPDATE filename_proposals SET
                status = 'applied',
                applied_at = CURRENT_TIMESTAMP
            WHERE id = ?;"#,
            params![prop.id],
        )?;

        tx.execute(
            r#"UPDATE file_operation_journal SET
                phase = 'db_committed',
                updated_at = CURRENT_TIMESTAMP
            WHERE operation_id = ? AND proposal_id = ?;"#,
            params![operation_id, prop.id],
        )?;

        tx.commit()?;

        prop.status = "applied".to_string();
        applied.push(prop);
    }

    Ok(FilenameProposalApplyResult {
        operation_id,
        applied,
        conflicts,
    })
}
