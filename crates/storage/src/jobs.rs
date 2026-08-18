use rusqlite::{params, Connection, Row};

use crate::error::StorageError;
use crate::models::{JobInput, JobRecord, JobStatus};

pub const JOB_SELECT: &str =
    "id, item_id, kind, status, payload_json, result_json, error, attempts, priority, not_before, created_at, updated_at, lease_until, heartbeat_at";

pub fn map_job_row(row: &Row) -> Result<JobRecord, rusqlite::Error> {
    let status_str: String = row.get(3)?;
    Ok(JobRecord {
        id: row.get(0)?,
        item_id: row.get(1)?,
        kind: row.get(2)?,
        status: JobStatus::from_str_loose(&status_str),
        payload_json: row.get(4)?,
        result_json: row.get(5)?,
        error: row.get(6)?,
        attempts: row.get(7)?,
        priority: row.get(8)?,
        not_before: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        lease_until: row.get(12)?,
        heartbeat_at: row.get(13)?,
    })
}

pub fn insert_job(conn: &Connection, job: &JobInput) -> Result<JobRecord, StorageError> {
    let status = job.status.unwrap_or(JobStatus::Pending);
    let status_str = status.as_str();

    let (lease_until, heartbeat_at) = if status == JobStatus::Running {
        let heartbeat = job.heartbeat_at.clone();
        let lease = job.lease_until.clone();
        (lease, heartbeat)
    } else {
        (job.lease_until.clone(), job.heartbeat_at.clone())
    };

    conn.execute(
        r#"INSERT INTO jobs (item_id, kind, status, payload_json, result_json, error, attempts, priority, not_before, lease_until, heartbeat_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        params![
            job.item_id,
            job.kind,
            status_str,
            job.payload_json,
            job.result_json,
            job.error,
            job.attempts,
            job.priority,
            job.not_before,
            lease_until,
            heartbeat_at,
        ],
    )?;

    let id = conn.last_insert_rowid();
    get_job(conn, id)?.ok_or_else(|| StorageError::NotFound(format!("job {}", id)))
}

pub fn queue_job(conn: &Connection, job: &JobInput) -> Result<JobRecord, StorageError> {
    insert_job(conn, job)
}

pub fn queue_chunk_job(
    conn: &Connection,
    item_id: i64,
    payload_json: &str,
) -> Result<Option<JobRecord>, StorageError> {
    if item_id <= 0 {
        return Err(StorageError::Validation(
            "item_id must be positive".to_string(),
        ));
    }

    let chunk_status: Option<String> = conn
        .query_row(
            "SELECT chunk_status FROM document_processing WHERE item_id = ?",
            params![item_id],
            |row| row.get(0),
        )
        .ok();

    if let Some(ref st) = chunk_status {
        if st == "chunked" {
            return Ok(None);
        }
    }

    // Check for existing pending or running chunk_document job
    let existing: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, status FROM jobs WHERE item_id = ? AND kind = 'chunk_document' AND status IN ('pending', 'running') ORDER BY id DESC LIMIT 1",
            params![item_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok();

    if let Some((existing_id, existing_status)) = existing {
        if existing_status == "pending" {
            let _ = conn.execute(
                "UPDATE document_processing SET chunk_status = 'queued', chunk_error = NULL, updated_at = CURRENT_TIMESTAMP WHERE item_id = ?",
                params![item_id],
            );
        }
        return get_job(conn, existing_id);
    }

    conn.execute(
        r#"INSERT INTO jobs (item_id, kind, status, payload_json, attempts, priority)
           VALUES (?, 'chunk_document', 'pending', ?, 0, 5)"#,
        params![item_id, payload_json],
    )?;
    let job_id = conn.last_insert_rowid();

    let _ = conn.execute(
        "UPDATE document_processing SET chunk_status = 'queued', chunk_error = NULL, updated_at = CURRENT_TIMESTAMP WHERE item_id = ?",
        params![item_id],
    );

    get_job(conn, job_id)
}

pub fn get_job(conn: &Connection, id: i64) -> Result<Option<JobRecord>, StorageError> {
    let mut stmt = conn.prepare(&format!("SELECT {} FROM jobs WHERE id = ?", JOB_SELECT))?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_job_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn list_jobs(conn: &Connection) -> Result<Vec<JobRecord>, StorageError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {} FROM jobs ORDER BY id DESC LIMIT 1000",
        JOB_SELECT
    ))?;
    let rows = stmt.query_map([], map_job_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn delete_job(conn: &Connection, id: i64) -> Result<bool, StorageError> {
    let count = conn.execute("DELETE FROM jobs WHERE id = ?", params![id])?;
    Ok(count > 0)
}

pub fn acquire_next_job(
    conn: &Connection,
    max_retries: i64,
) -> Result<Option<JobRecord>, StorageError> {
    let candidate: Option<i64> = conn
        .query_row(
            r#"SELECT id FROM jobs
               WHERE (status = 'pending' OR (status = 'failed' AND attempts < ?))
                 AND (not_before IS NULL OR not_before <= CURRENT_TIMESTAMP)
               ORDER BY priority DESC, id ASC LIMIT 1"#,
            params![max_retries],
            |row| row.get(0),
        )
        .ok();

    let id = match candidate {
        Some(id) => id,
        None => return Ok(None),
    };

    let affected = conn.execute(
        r#"UPDATE jobs SET status = 'running', attempts = attempts + 1, error = NULL,
                          lease_until = datetime(CURRENT_TIMESTAMP, '+120 seconds'),
                          heartbeat_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
           WHERE id = ? AND (status = 'pending' OR (status = 'failed' AND attempts < ?))"#,
        params![id, max_retries],
    )?;

    if affected != 1 {
        return Ok(None);
    }

    get_job(conn, id)
}

pub fn acquire_next_durable_job(
    conn: &Connection,
    max_retries: i64,
) -> Result<Option<JobRecord>, StorageError> {
    let candidate: Option<i64> = conn
        .query_row(
            r#"SELECT id FROM jobs
               WHERE kind IN ('reindex_item', 'blob_recovery', 'chunk_document')
                 AND (status = 'pending' OR (status = 'failed' AND attempts < ?))
                 AND (not_before IS NULL OR not_before <= CURRENT_TIMESTAMP)
               ORDER BY priority DESC, id ASC LIMIT 1"#,
            params![max_retries],
            |row| row.get(0),
        )
        .ok();

    let id = match candidate {
        Some(id) => id,
        None => return Ok(None),
    };

    let affected = conn.execute(
        r#"UPDATE jobs SET status = 'running', attempts = attempts + 1, error = NULL,
                          lease_until = datetime(CURRENT_TIMESTAMP, '+120 seconds'),
                          heartbeat_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
           WHERE id = ? AND kind IN ('reindex_item', 'blob_recovery', 'chunk_document')
             AND (status = 'pending' OR (status = 'failed' AND attempts < ?))"#,
        params![id, max_retries],
    )?;

    if affected != 1 {
        return Ok(None);
    }

    get_job(conn, id)
}

pub fn acquire_job(
    conn: &Connection,
    id: i64,
    max_retries: i64,
) -> Result<Option<JobRecord>, StorageError> {
    let affected = conn.execute(
        r#"UPDATE jobs SET status = 'running', attempts = attempts + 1, error = NULL,
                          lease_until = datetime(CURRENT_TIMESTAMP, '+120 seconds'),
                          heartbeat_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
           WHERE id = ? AND (status = 'pending' OR (status = 'failed' AND attempts < ?))
             AND (not_before IS NULL OR not_before <= CURRENT_TIMESTAMP)"#,
        params![id, max_retries],
    )?;

    if affected != 1 {
        return Ok(None);
    }

    get_job(conn, id)
}

pub fn complete_job(
    conn: &Connection,
    id: i64,
    result_json: &str,
) -> Result<JobRecord, StorageError> {
    let affected = conn.execute(
        r#"UPDATE jobs SET status = 'done', result_json = ?, error = NULL,
                          lease_until = NULL, heartbeat_at = NULL, updated_at = CURRENT_TIMESTAMP
           WHERE id = ? AND status = 'running'"#,
        params![result_json, id],
    )?;

    if affected == 0 {
        return Err(StorageError::NotFound(format!(
            "job {} is not in running state",
            id
        )));
    }

    get_job(conn, id)?.ok_or_else(|| StorageError::NotFound(format!("job {}", id)))
}

pub fn fail_job(
    conn: &Connection,
    id: i64,
    err_message: &str,
    _max_retries: i64,
) -> Result<JobRecord, StorageError> {
    let affected = conn.execute(
        r#"UPDATE jobs SET status = 'failed', error = ?,
                          lease_until = NULL, heartbeat_at = NULL, updated_at = CURRENT_TIMESTAMP
           WHERE id = ? AND status = 'running'"#,
        params![err_message, id],
    )?;

    if affected == 0 {
        return Err(StorageError::NotFound(format!(
            "job {} is not in running state",
            id
        )));
    }

    get_job(conn, id)?.ok_or_else(|| StorageError::NotFound(format!("job {}", id)))
}

pub fn heartbeat_job(conn: &Connection, id: i64) -> Result<bool, StorageError> {
    let affected = conn.execute(
        r#"UPDATE jobs SET lease_until = datetime(CURRENT_TIMESTAMP, '+120 seconds'),
                          heartbeat_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
           WHERE id = ? AND status = 'running'"#,
        params![id],
    )?;
    Ok(affected == 1)
}

pub fn recover_stale_jobs(conn: &Connection, max_retries: i64) -> Result<i64, StorageError> {
    let retries = if max_retries <= 0 { 3 } else { max_retries };
    let affected = conn.execute(
        r#"UPDATE jobs
           SET status = CASE WHEN attempts < ? THEN 'pending' ELSE 'failed' END,
               error = CASE WHEN attempts < ? THEN error ELSE COALESCE(error, 'job lease expired') END,
               lease_until = NULL, heartbeat_at = NULL, updated_at = CURRENT_TIMESTAMP
           WHERE status = 'running' AND ((lease_until IS NOT NULL AND lease_until <= CURRENT_TIMESTAMP)
             OR (lease_until IS NULL AND updated_at <= datetime(CURRENT_TIMESTAMP, '-120 seconds')))"#,
        params![retries, retries],
    )?;
    Ok(affected as i64)
}

pub fn retry_job(conn: &Connection, id: i64) -> Result<JobRecord, StorageError> {
    let affected = conn.execute(
        r#"UPDATE jobs SET status = 'pending', error = NULL, lease_until = NULL, heartbeat_at = NULL, updated_at = CURRENT_TIMESTAMP
           WHERE id = ?"#,
        params![id],
    )?;

    if affected == 0 {
        return Err(StorageError::NotFound(format!("job {}", id)));
    }

    get_job(conn, id)?.ok_or_else(|| StorageError::NotFound(format!("job {}", id)))
}
