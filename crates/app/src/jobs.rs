use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use tokio::sync::{watch, Mutex};
use toth_etl::ExtractOptions;
use toth_storage::Database;
use tracing::{error, info, warn};

use crate::error::AppError;

pub const MAX_JOB_ATTEMPTS: i64 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobView {
    pub id: i64,
    pub item_id: Option<i64>,
    pub kind: String,
    pub status: String,
    pub payload_json: Option<String>,
    pub result_json: Option<String>,
    pub error: Option<String>,
    pub attempts: i64,
    pub priority: i64,
    pub not_before: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub lease_until: Option<String>,
    pub heartbeat_at: Option<String>,
}

fn map_job_row(row: &Row) -> Result<JobView, rusqlite::Error> {
    Ok(JobView {
        id: row.get(0)?,
        item_id: row.get(1)?,
        kind: row.get(2)?,
        status: row.get(3)?,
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

const SELECT_JOB_SQL: &str = r#"
SELECT id, item_id, kind, status, payload_json, result_json,
       error, attempts, priority, not_before, created_at, updated_at,
       lease_until, heartbeat_at
FROM jobs
"#;

pub fn list_jobs(conn: &Connection) -> Result<Vec<JobView>, AppError> {
    let sql = format!("{SELECT_JOB_SQL} ORDER BY priority DESC, id DESC LIMIT 500");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], map_job_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn get_job(conn: &Connection, id: i64) -> Result<Option<JobView>, AppError> {
    let sql = format!("{SELECT_JOB_SQL} WHERE id = ?");
    let job = conn.query_row(&sql, params![id], map_job_row).optional()?;
    Ok(job)
}

pub fn retry_job(conn: &mut Connection, id: i64) -> Result<JobView, AppError> {
    let job = get_job(conn, id)?.ok_or_else(|| AppError::NotFound(format!("job {id}")))?;

    if job.status != "failed" {
        return Err(AppError::InvalidInput(format!(
            "only failed jobs can be retried (current status: {})",
            job.status
        )));
    }

    if job.attempts >= MAX_JOB_ATTEMPTS {
        return Err(AppError::InvalidInput(
            "job retry budget is exhausted".to_string(),
        ));
    }

    conn.execute(
        r#"UPDATE jobs SET
            status = 'pending',
            error = NULL,
            lease_until = NULL,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = ?;"#,
        params![id],
    )?;

    get_job(conn, id)?.ok_or_else(|| AppError::NotFound(format!("job {id}")))
}

pub fn claim_next_job(
    conn: &mut Connection,
    max_attempts: i64,
) -> Result<Option<JobView>, AppError> {
    let tx = conn.transaction()?;

    let candidate_id: Option<i64> = tx
        .query_row(
            r#"SELECT id FROM jobs
               WHERE status = 'pending' AND attempts < ?
                 AND (not_before IS NULL OR not_before <= CURRENT_TIMESTAMP)
               ORDER BY priority DESC, id ASC LIMIT 1"#,
            params![max_attempts],
            |r| r.get(0),
        )
        .optional()?;

    let job_id = match candidate_id {
        Some(id) => id,
        None => return Ok(None),
    };

    tx.execute(
        r#"UPDATE jobs SET
            status = 'running',
            attempts = attempts + 1,
            lease_until = datetime('now', '+5 minutes'),
            heartbeat_at = CURRENT_TIMESTAMP,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = ? AND status = 'pending';"#,
        params![job_id],
    )?;

    let job = tx.query_row(
        &format!("{SELECT_JOB_SQL} WHERE id = ?"),
        params![job_id],
        map_job_row,
    )?;

    tx.commit()?;
    Ok(Some(job))
}

pub fn complete_job(conn: &mut Connection, id: i64, result_json: &str) -> Result<(), AppError> {
    conn.execute(
        r#"UPDATE jobs SET
            status = 'done',
            result_json = ?,
            error = NULL,
            lease_until = NULL,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = ?;"#,
        params![result_json, id],
    )?;
    Ok(())
}

pub fn fail_job(
    conn: &mut Connection,
    id: i64,
    error_message: &str,
    max_attempts: i64,
) -> Result<(), AppError> {
    let job = get_job(conn, id)?.ok_or_else(|| AppError::NotFound(format!("job {id}")))?;

    let new_status = if job.attempts >= max_attempts {
        "failed"
    } else {
        "pending"
    };

    conn.execute(
        r#"UPDATE jobs SET
            status = ?,
            error = ?,
            lease_until = NULL,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = ?;"#,
        params![new_status, error_message, id],
    )?;

    Ok(())
}

pub fn heartbeat_job(conn: &mut Connection, id: i64) -> Result<(), AppError> {
    conn.execute(
        r#"UPDATE jobs SET
            lease_until = datetime('now', '+5 minutes'),
            heartbeat_at = CURRENT_TIMESTAMP
        WHERE id = ? AND status = 'running';"#,
        params![id],
    )?;
    Ok(())
}

pub fn recover_stale_jobs(conn: &mut Connection, max_attempts: i64) -> Result<usize, AppError> {
    let rows = conn.execute(
        r#"UPDATE jobs SET
            status = CASE WHEN attempts >= ? THEN 'failed' ELSE 'pending' END,
            lease_until = NULL,
            updated_at = CURRENT_TIMESTAMP
        WHERE status = 'running' AND lease_until IS NOT NULL AND lease_until < CURRENT_TIMESTAMP;"#,
        params![max_attempts],
    )?;
    Ok(rows)
}

/// Spawns a background durable job worker loop that claims and executes jobs.
/// Returns a watch sender that cancels the worker when dropped or set to true.
pub fn start_job_worker(
    db: Arc<Mutex<Database>>,
    options: ExtractOptions,
    attachment_dir: PathBuf,
) -> watch::Sender<bool> {
    let (tx, mut rx) = watch::channel(false);

    tokio::spawn(async move {
        info!("Starting Toth durable job worker");
        let mut interval = tokio::time::interval(Duration::from_millis(500));

        loop {
            tokio::select! {
                _ = interval.tick() => {},
                _ = rx.changed() => {
                    if *rx.borrow() {
                        info!("Shutting down Toth job worker");
                        break;
                    }
                }
            }

            let claimed_job = {
                let mut db_guard = db.lock().await;
                let conn = db_guard.conn_mut();
                let _ = recover_stale_jobs(conn, MAX_JOB_ATTEMPTS);
                claim_next_job(conn, MAX_JOB_ATTEMPTS)
            };

            let job = match claimed_job {
                Ok(Some(j)) => j,
                Ok(None) => continue,
                Err(e) => {
                    warn!("Error claiming next job: {e}");
                    continue;
                }
            };

            // Execute job
            let job_id = job.id;
            let result = match job.kind.as_str() {
                "chunk_document" => {
                    if let Some(item_id) = job.item_id {
                        let mut db_guard = db.lock().await;
                        let conn = db_guard.conn_mut();
                        crate::staged::chunk_item(conn, &attachment_dir, item_id, &options)
                            .map(|res| serde_json::to_string(&res).unwrap_or_default())
                    } else {
                        Err(AppError::InvalidInput("job item_id missing".to_string()))
                    }
                }
                "reindex_item" => {
                    if let Some(item_id) = job.item_id {
                        let mut db_guard = db.lock().await;
                        let conn = db_guard.conn_mut();
                        crate::search::rebuild_fts(conn).map(|_| {
                            serde_json::json!({"status":"reindexed","item_id":item_id}).to_string()
                        })
                    } else {
                        Err(AppError::InvalidInput("job item_id missing".to_string()))
                    }
                }
                _ => Err(AppError::InvalidInput(format!(
                    "unsupported job kind: {}",
                    job.kind
                ))),
            };

            let mut db_guard = db.lock().await;
            let conn = db_guard.conn_mut();
            match result {
                Ok(result_json) => {
                    let _ = complete_job(conn, job_id, &result_json);
                }
                Err(e) => {
                    error!("Job {job_id} failed: {e}");
                    let _ = fail_job(conn, job_id, &e.to_string(), MAX_JOB_ATTEMPTS);
                }
            }
        }
    });

    tx
}
