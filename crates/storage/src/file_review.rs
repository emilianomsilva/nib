use rusqlite::types::Value;
use rusqlite::{params, Connection, Row};

use crate::error::{validate_sha256, StorageError};
use crate::models::{
    DuplicateReviewRecord, ExternalFileRecord, FileOperationJournalRecord, FilenameProposalRecord,
};

pub const EXTERNAL_FILE_SELECT: &str = r#"SELECT ef.id, ef.document_id, COALESCE(li.id, 0), ef.role, ef.original_path, ef.current_path, ef.sha256, ef.size, ef.mtime_ns, ef.path_version, ef.state, ef.updated_at
FROM external_files ef JOIN documents d ON d.id = ef.document_id LEFT JOIN library_items li ON li.sha256 = d.sha256"#;

pub fn map_external_file_row(row: &Row) -> Result<ExternalFileRecord, rusqlite::Error> {
    Ok(ExternalFileRecord {
        id: row.get(0)?,
        document_id: row.get(1)?,
        item_id: row.get(2)?,
        role: row.get(3)?,
        original_path: row.get(4)?,
        current_path: row.get(5)?,
        sha256: row.get(6)?,
        size: row.get(7)?,
        mtime_ns: row.get(8)?,
        path_version: row.get(9)?,
        state: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

pub fn ensure_external_file(
    conn: &Connection,
    file: &ExternalFileRecord,
) -> Result<ExternalFileRecord, StorageError> {
    if file.document_id <= 0 || file.current_path.is_empty() {
        return Err(StorageError::Validation(
            "invalid external file record".to_string(),
        ));
    }
    validate_sha256(&file.sha256)?;

    let role = if file.role.is_empty() {
        "document_source"
    } else {
        &file.role
    };
    let orig = if file.original_path.is_empty() {
        &file.current_path
    } else {
        &file.original_path
    };
    let state = if file.state.is_empty() {
        "active"
    } else {
        &file.state
    };
    let path_ver = if file.path_version <= 0 {
        1
    } else {
        file.path_version
    };

    conn.execute(
        r#"INSERT INTO external_files (document_id, role, original_path, current_path, sha256, size, mtime_ns, path_version, state)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
           ON CONFLICT(document_id, role) DO UPDATE SET
               original_path = excluded.original_path,
               current_path = excluded.current_path,
               sha256 = excluded.sha256,
               size = excluded.size,
               mtime_ns = excluded.mtime_ns,
               state = excluded.state,
               updated_at = CURRENT_TIMESTAMP"#,
        params![
            file.document_id,
            role,
            orig,
            file.current_path,
            file.sha256,
            file.size,
            file.mtime_ns,
            path_ver,
            state,
        ],
    )?;

    get_external_file_by_document(conn, file.document_id, role)?.ok_or_else(|| {
        StorageError::NotFound(format!("external file for doc {}", file.document_id))
    })
}

pub fn get_external_file(
    conn: &Connection,
    id: i64,
) -> Result<Option<ExternalFileRecord>, StorageError> {
    let sql = format!("{} WHERE ef.id = ?", EXTERNAL_FILE_SELECT);
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_external_file_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn get_external_file_by_document(
    conn: &Connection,
    document_id: i64,
    role: &str,
) -> Result<Option<ExternalFileRecord>, StorageError> {
    let sql = format!(
        "{} WHERE ef.document_id = ? AND ef.role = ?",
        EXTERNAL_FILE_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![document_id, role])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_external_file_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn list_external_files(
    conn: &Connection,
    item_ids: &[i64],
    limit: usize,
) -> Result<Vec<ExternalFileRecord>, StorageError> {
    let lim = if limit == 0 || limit > 1000 {
        1000
    } else {
        limit
    };
    let mut sql = format!(
        "{} WHERE ef.role = 'document_source' AND ef.state <> 'trashed'",
        EXTERNAL_FILE_SELECT
    );
    let mut params_vec: Vec<Value> = Vec::new();

    let valid_ids: Vec<i64> = item_ids.iter().copied().filter(|&id| id > 0).collect();
    if !valid_ids.is_empty() {
        let placeholders = valid_ids
            .iter()
            .map(|_| "?")
            .collect::<Vec<&str>>()
            .join(",");
        sql.push_str(&format!(" AND li.id IN ({})", placeholders));
        for id in valid_ids {
            params_vec.push(Value::Integer(id));
        }
    }

    sql.push_str(" ORDER BY ef.id LIMIT ?");
    params_vec.push(Value::Integer(lim as i64));

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
        .iter()
        .map(|p| p as &dyn rusqlite::ToSql)
        .collect();
    let rows = stmt.query_map(param_refs.as_slice(), map_external_file_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub fn update_external_file_path(
    conn: &Connection,
    id: i64,
    expected_version: i64,
    expected_hash: &str,
    expected_size: i64,
    path: &str,
    mtime_ns: i64,
    state: &str,
) -> Result<(), StorageError> {
    let affected = conn.execute(
        r#"UPDATE external_files SET current_path = ?, mtime_ns = ?, path_version = path_version + 1,
                                     state = ?, updated_at = CURRENT_TIMESTAMP
           WHERE id = ? AND path_version = ? AND sha256 = ? AND size = ? AND state <> 'trashed'"#,
        params![
            path,
            mtime_ns,
            state,
            id,
            expected_version,
            expected_hash,
            expected_size,
        ],
    )?;

    if affected != 1 {
        return Err(StorageError::Conflict(
            "external file state changed".to_string(),
        ));
    }
    Ok(())
}

pub fn set_external_file_state(
    conn: &Connection,
    id: i64,
    state: &str,
    current_path: Option<&str>,
) -> Result<(), StorageError> {
    let affected = conn.execute(
        r#"UPDATE external_files SET state = ?,
                                     current_path = COALESCE(NULLIF(?, ''), current_path),
                                     updated_at = CURRENT_TIMESTAMP
           WHERE id = ?"#,
        params![state, current_path.unwrap_or(""), id],
    )?;

    if affected != 1 {
        return Err(StorageError::NotFound(format!("external file {}", id)));
    }
    Ok(())
}

pub const FILENAME_PROPOSAL_SELECT: &str = r#"id, external_file_id, item_id, current_path, proposed_name, proposed_path, metadata_fingerprint, expected_sha256, expected_size, expected_path_version, status, reason, created_at, applied_at, error"#;

pub fn map_filename_proposal_row(row: &Row) -> Result<FilenameProposalRecord, rusqlite::Error> {
    Ok(FilenameProposalRecord {
        id: row.get(0)?,
        external_file_id: row.get(1)?,
        item_id: row.get(2)?,
        current_path: row.get(3)?,
        proposed_name: row.get(4)?,
        proposed_path: row.get(5)?,
        metadata_fingerprint: row.get(6)?,
        expected_sha256: row.get(7)?,
        expected_size: row.get(8)?,
        expected_path_version: row.get(9)?,
        status: row.get(10)?,
        reason: row.get(11)?,
        created_at: row.get(12)?,
        applied_at: row.get(13)?,
        error: row.get(14)?,
    })
}

pub fn insert_filename_proposal(
    conn: &Connection,
    proposal: &FilenameProposalRecord,
) -> Result<FilenameProposalRecord, StorageError> {
    conn.execute(
        r#"INSERT OR IGNORE INTO filename_proposals (external_file_id, item_id, current_path, proposed_name, proposed_path, metadata_fingerprint, expected_sha256, expected_size, expected_path_version, status, reason)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'pending', ?)"#,
        params![
            proposal.external_file_id,
            proposal.item_id,
            proposal.current_path,
            proposal.proposed_name,
            proposal.proposed_path,
            proposal.metadata_fingerprint,
            proposal.expected_sha256,
            proposal.expected_size,
            proposal.expected_path_version,
            proposal.reason,
        ],
    )?;

    let sql = format!(
        "SELECT {} FROM filename_proposals WHERE external_file_id = ? AND proposed_path = ? AND metadata_fingerprint = ? AND status = 'pending' ORDER BY id DESC LIMIT 1",
        FILENAME_PROPOSAL_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![
        proposal.external_file_id,
        proposal.proposed_path,
        proposal.metadata_fingerprint,
    ])?;
    if let Some(row) = rows.next()? {
        Ok(map_filename_proposal_row(row)?)
    } else {
        Err(StorageError::NotFound(
            "filename proposal not found".to_string(),
        ))
    }
}

pub fn get_filename_proposal(
    conn: &Connection,
    id: i64,
) -> Result<Option<FilenameProposalRecord>, StorageError> {
    let sql = format!(
        "SELECT {} FROM filename_proposals WHERE id = ?",
        FILENAME_PROPOSAL_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_filename_proposal_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn list_filename_proposals(
    conn: &Connection,
    item_ids: &[i64],
    limit: usize,
) -> Result<Vec<FilenameProposalRecord>, StorageError> {
    let lim = if limit == 0 || limit > 1000 {
        1000
    } else {
        limit
    };
    let mut sql = format!(
        "SELECT {} FROM filename_proposals WHERE status = 'pending'",
        FILENAME_PROPOSAL_SELECT
    );
    let mut params_vec: Vec<Value> = Vec::new();

    let valid_ids: Vec<i64> = item_ids.iter().copied().filter(|&id| id > 0).collect();
    if !valid_ids.is_empty() {
        let placeholders = valid_ids
            .iter()
            .map(|_| "?")
            .collect::<Vec<&str>>()
            .join(",");
        sql.push_str(&format!(" AND item_id IN ({})", placeholders));
        for id in valid_ids {
            params_vec.push(Value::Integer(id));
        }
    }

    sql.push_str(" ORDER BY id LIMIT ?");
    params_vec.push(Value::Integer(lim as i64));

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
        .iter()
        .map(|p| p as &dyn rusqlite::ToSql)
        .collect();
    let rows = stmt.query_map(param_refs.as_slice(), map_filename_proposal_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn set_filename_proposal_status(
    conn: &Connection,
    id: i64,
    status: &str,
    message: &str,
) -> Result<(), StorageError> {
    let affected = conn.execute(
        r#"UPDATE filename_proposals
           SET status = ?,
               reason = CASE WHEN ? <> '' THEN ? ELSE reason END,
               error = CASE WHEN ? <> '' THEN ? ELSE error END,
               applied_at = CASE WHEN ? = 'applied' THEN CURRENT_TIMESTAMP ELSE applied_at END
           WHERE id = ?"#,
        params![status, message, message, message, message, status, id],
    )?;

    if affected != 1 {
        return Err(StorageError::NotFound(format!("filename proposal {}", id)));
    }
    Ok(())
}

pub const DUPLICATE_REVIEW_SELECT: &str = r#"id, left_item_id, right_item_id, left_version, right_version, left_sha256, right_sha256, match_reason, status, decision, resolution_json, created_at, updated_at"#;

pub fn map_duplicate_review_row(row: &Row) -> Result<DuplicateReviewRecord, rusqlite::Error> {
    Ok(DuplicateReviewRecord {
        id: row.get(0)?,
        left_item_id: row.get(1)?,
        right_item_id: row.get(2)?,
        left_version: row.get(3)?,
        right_version: row.get(4)?,
        left_sha256: row.get(5)?,
        right_sha256: row.get(6)?,
        match_reason: row.get(7)?,
        status: row.get(8)?,
        decision: row.get(9)?,
        resolution_json: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

pub fn ensure_duplicate_review(
    conn: &Connection,
    mut review: DuplicateReviewRecord,
) -> Result<DuplicateReviewRecord, StorageError> {
    if review.left_item_id <= 0
        || review.right_item_id <= 0
        || review.left_item_id == review.right_item_id
    {
        return Err(StorageError::Validation(
            "invalid duplicate review IDs".to_string(),
        ));
    }

    if review.left_item_id > review.right_item_id {
        std::mem::swap(&mut review.left_item_id, &mut review.right_item_id);
        std::mem::swap(&mut review.left_version, &mut review.right_version);
        std::mem::swap(&mut review.left_sha256, &mut review.right_sha256);
    }

    conn.execute(
        r#"INSERT INTO duplicate_reviews (left_item_id, right_item_id, left_version, right_version, left_sha256, right_sha256, match_reason)
           VALUES (?, ?, ?, ?, ?, ?, ?)
           ON CONFLICT(left_item_id, right_item_id) DO UPDATE SET
               left_version = excluded.left_version,
               right_version = excluded.right_version,
               left_sha256 = excluded.left_sha256,
               right_sha256 = excluded.right_sha256,
               match_reason = excluded.match_reason,
               status = CASE WHEN duplicate_reviews.left_version <> excluded.left_version
                               OR duplicate_reviews.right_version <> excluded.right_version
                               OR COALESCE(duplicate_reviews.left_sha256, '') <> COALESCE(excluded.left_sha256, '')
                               OR COALESCE(duplicate_reviews.right_sha256, '') <> COALESCE(excluded.right_sha256, '')
                             THEN 'pending' ELSE duplicate_reviews.status END,
               decision = CASE WHEN duplicate_reviews.left_version <> excluded.left_version
                                 OR duplicate_reviews.right_version <> excluded.right_version
                                 OR COALESCE(duplicate_reviews.left_sha256, '') <> COALESCE(excluded.left_sha256, '')
                                 OR COALESCE(duplicate_reviews.right_sha256, '') <> COALESCE(excluded.right_sha256, '')
                               THEN NULL ELSE duplicate_reviews.decision END,
               updated_at = CURRENT_TIMESTAMP"#,
        params![
            review.left_item_id,
            review.right_item_id,
            review.left_version,
            review.right_version,
            review.left_sha256,
            review.right_sha256,
            review.match_reason,
        ],
    )?;

    get_duplicate_review_by_pair(conn, review.left_item_id, review.right_item_id)?
        .ok_or_else(|| StorageError::NotFound("duplicate review not found".to_string()))
}

pub fn get_duplicate_review(
    conn: &Connection,
    id: i64,
) -> Result<Option<DuplicateReviewRecord>, StorageError> {
    let sql = format!(
        "SELECT {} FROM duplicate_reviews WHERE id = ?",
        DUPLICATE_REVIEW_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_duplicate_review_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn get_duplicate_review_by_pair(
    conn: &Connection,
    left: i64,
    right: i64,
) -> Result<Option<DuplicateReviewRecord>, StorageError> {
    let sql = format!(
        "SELECT {} FROM duplicate_reviews WHERE left_item_id = ? AND right_item_id = ?",
        DUPLICATE_REVIEW_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![left, right])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_duplicate_review_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn list_duplicate_reviews(
    conn: &Connection,
    status: Option<&str>,
    limit: usize,
) -> Result<Vec<DuplicateReviewRecord>, StorageError> {
    let lim = if limit == 0 || limit > 1000 {
        1000
    } else {
        limit
    };
    let mut sql = format!("SELECT {} FROM duplicate_reviews", DUPLICATE_REVIEW_SELECT);
    let mut params_vec: Vec<Value> = Vec::new();

    if let Some(st) = status {
        if !st.trim().is_empty() {
            sql.push_str(" WHERE status = ?");
            params_vec.push(Value::Text(st.to_string()));
        }
    }

    sql.push_str(" ORDER BY updated_at DESC, id DESC LIMIT ?");
    params_vec.push(Value::Integer(lim as i64));

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
        .iter()
        .map(|p| p as &dyn rusqlite::ToSql)
        .collect();
    let rows = stmt.query_map(param_refs.as_slice(), map_duplicate_review_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn set_duplicate_review_resolution(
    conn: &Connection,
    id: i64,
    status: &str,
    decision: &str,
    left_version: i64,
    right_version: i64,
) -> Result<(), StorageError> {
    let resolution_json = format!(r#"{{"decision":"{}"}}"#, decision);
    let affected = conn.execute(
        r#"UPDATE duplicate_reviews
           SET status = ?, decision = ?, left_version = ?, right_version = ?, resolution_json = ?, updated_at = CURRENT_TIMESTAMP
           WHERE id = ?"#,
        params![status, decision, left_version, right_version, resolution_json, id],
    )?;

    if affected != 1 {
        return Err(StorageError::NotFound(format!("duplicate review {}", id)));
    }
    Ok(())
}

pub const FILE_OPERATION_SELECT: &str = r#"id, operation_id, kind, external_file_id, proposal_id, review_id, item_id, source_path, target_path, expected_sha256, expected_size, expected_path_version, phase, error, updated_at"#;

pub fn map_file_operation_row(row: &Row) -> Result<FileOperationJournalRecord, rusqlite::Error> {
    Ok(FileOperationJournalRecord {
        id: row.get(0)?,
        operation_id: row.get(1)?,
        kind: row.get(2)?,
        external_file_id: row.get(3)?,
        proposal_id: row.get(4)?,
        review_id: row.get(5)?,
        item_id: row.get(6)?,
        source_path: row.get(7)?,
        target_path: row.get(8)?,
        expected_sha256: row.get(9)?,
        expected_size: row.get(10)?,
        expected_path_version: row.get(11)?,
        phase: row.get(12)?,
        error: row.get(13)?,
        updated_at: row.get(14)?,
    })
}

pub fn insert_file_operation_journal(
    conn: &Connection,
    op: &FileOperationJournalRecord,
) -> Result<FileOperationJournalRecord, StorageError> {
    conn.execute(
        r#"INSERT INTO file_operation_journal (operation_id, kind, external_file_id, proposal_id, review_id, item_id, source_path, target_path, expected_sha256, expected_size, expected_path_version, phase, error)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        params![
            op.operation_id,
            op.kind,
            op.external_file_id,
            op.proposal_id,
            op.review_id,
            op.item_id,
            op.source_path,
            op.target_path,
            op.expected_sha256,
            op.expected_size,
            op.expected_path_version,
            op.phase,
            op.error,
        ],
    )?;

    let id = conn.last_insert_rowid();
    get_file_operation_journal(conn, id)?
        .ok_or_else(|| StorageError::NotFound(format!("file operation {}", id)))
}

pub fn get_file_operation_journal(
    conn: &Connection,
    id: i64,
) -> Result<Option<FileOperationJournalRecord>, StorageError> {
    let sql = format!(
        "SELECT {} FROM file_operation_journal WHERE id = ?",
        FILE_OPERATION_SELECT
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_file_operation_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn update_file_operation_journal(
    conn: &Connection,
    id: i64,
    phase: &str,
    error: Option<&str>,
) -> Result<(), StorageError> {
    conn.execute(
        "UPDATE file_operation_journal SET phase = ?, error = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        params![phase, error, id],
    )?;
    Ok(())
}

pub fn list_file_operation_journals(
    conn: &Connection,
    operation_id: Option<&str>,
    limit: usize,
) -> Result<Vec<FileOperationJournalRecord>, StorageError> {
    let lim = if limit == 0 || limit > 1000 {
        1000
    } else {
        limit
    };
    let mut sql = format!(
        "SELECT {} FROM file_operation_journal",
        FILE_OPERATION_SELECT
    );
    let mut params_vec: Vec<Value> = Vec::new();

    if let Some(op_id) = operation_id {
        if !op_id.trim().is_empty() {
            sql.push_str(" WHERE operation_id = ?");
            params_vec.push(Value::Text(op_id.to_string()));
        }
    }

    sql.push_str(" ORDER BY id LIMIT ?");
    params_vec.push(Value::Integer(lim as i64));

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec
        .iter()
        .map(|p| p as &dyn rusqlite::ToSql)
        .collect();
    let rows = stmt.query_map(param_refs.as_slice(), map_file_operation_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}
