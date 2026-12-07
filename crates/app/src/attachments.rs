use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use hex::encode as hex_encode;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub id: i64,
    pub document_id: i64,
    pub item_id: Option<i64>,
    pub path: String,
    pub mime_type: Option<String>,
    pub size: i64,
    pub sha256: String,
    pub blob_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentUploadResult {
    pub attachment: Attachment,
    pub duplicate: bool,
    pub chunk_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlobRecoveryReport {
    pub applied: bool,
    pub candidates: Vec<String>,
    pub removed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlobGcResult {
    pub scanned: usize,
    pub unreferenced: usize,
    pub reclaimed_bytes: u64,
    pub applied: bool,
}

fn map_attachment_row(row: &Row) -> Result<Attachment, rusqlite::Error> {
    Ok(Attachment {
        id: row.get(0)?,
        document_id: row.get(1)?,
        path: row.get(2)?,
        mime_type: row.get(3)?,
        size: row.get(4)?,
        sha256: row.get(5)?,
        item_id: row.get(6)?,
        blob_path: row.get(7)?,
    })
}

const SELECT_ATTACHMENT_SQL: &str =
    "SELECT id, document_id, path, mime_type, size, sha256, item_id, blob_path FROM attachments";

/// Save blob bytes in content-addressed storage: `blobs/ab/cd/{sha256}`.
/// Returns (sha256_hex, size_bytes, relative_blob_path).
pub fn save_blob_content(
    attachment_dir: &Path,
    content: &[u8],
) -> Result<(String, i64, String), AppError> {
    let mut hasher = Sha256::new();
    hasher.update(content);
    let hash_hex = hex_encode(hasher.finalize());
    let size = content.len() as i64;

    let prefix1 = &hash_hex[0..2];
    let prefix2 = &hash_hex[2..4];
    let rel_path = format!("blobs/{prefix1}/{prefix2}/{hash_hex}");
    let abs_path = attachment_dir.join(&rel_path);

    if let Some(parent) = abs_path.parent() {
        fs::create_dir_all(parent)?;
    }

    if !abs_path.exists() {
        let temp_path = abs_path.with_extension("tmp");
        let mut file = File::create(&temp_path)?;
        file.write_all(content)?;
        file.sync_all()?;
        fs::rename(temp_path, &abs_path)?;
    }

    Ok((hash_hex, size, rel_path))
}

/// Save file at source_path in content-addressed storage.
pub fn save_blob_file(
    attachment_dir: &Path,
    source_path: &Path,
) -> Result<(String, i64, String), AppError> {
    let mut file = File::open(source_path)?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)?;
    save_blob_content(attachment_dir, &buffer)
}

pub fn list_attachments(conn: &Connection, item_id: i64) -> Result<Vec<Attachment>, AppError> {
    let sql = format!("{SELECT_ATTACHMENT_SQL} WHERE item_id = ? ORDER BY id ASC");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![item_id], map_attachment_row)?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }

    if list.is_empty() {
        let mut doc_stmt = conn.prepare(
            "SELECT d.id, d.current_path, d.sha256 FROM documents d JOIN library_items li ON li.sha256 = d.sha256 WHERE li.id = ?",
        )?;
        let doc_rows = doc_stmt.query_map(params![item_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        for r in doc_rows {
            let (doc_id, path, sha256) = r?;
            let size = std::fs::metadata(&path)
                .map(|m| m.len() as i64)
                .unwrap_or(0);
            let mime = detect_mime_type(&path);
            list.push(Attachment {
                id: doc_id,
                document_id: doc_id,
                item_id: Some(item_id),
                path,
                mime_type: mime,
                size,
                sha256,
                blob_path: None,
            });
        }
    }

    Ok(list)
}

pub fn get_attachment(conn: &Connection, id: i64) -> Result<Option<Attachment>, AppError> {
    let sql = format!("{SELECT_ATTACHMENT_SQL} WHERE id = ?");
    let att = conn
        .query_row(&sql, params![id], map_attachment_row)
        .optional()?;
    Ok(att)
}

pub fn upload_attachment(
    conn: &mut Connection,
    attachment_dir: &Path,
    item_id: i64,
    name: &str,
    content: &[u8],
) -> Result<AttachmentUploadResult, AppError> {
    if item_id <= 0 {
        return Err(AppError::InvalidInput(
            "item_id must be positive".to_string(),
        ));
    }

    // Verify item exists
    let item_exists: bool = conn
        .query_row(
            "SELECT 1 FROM library_items WHERE id = ?",
            params![item_id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);

    if !item_exists {
        return Err(AppError::NotFound(format!("item {item_id}")));
    }

    let (hash_hex, size, rel_path) = save_blob_content(attachment_dir, content)?;

    let mime_type = detect_mime_type(name);

    let doc_id: i64 = {
        let tx = conn.transaction()?;
        tx.execute(
            r#"INSERT INTO documents (sha256, original_path, current_path, archived)
               VALUES (?, ?, ?, 0)
               ON CONFLICT(sha256) DO UPDATE SET current_path = excluded.current_path;"#,
            params![hash_hex, name, rel_path],
        )?;

        let id: i64 = tx.query_row(
            "SELECT id FROM documents WHERE sha256 = ?",
            params![hash_hex],
            |r| r.get(0),
        )?;
        tx.commit()?;
        id
    };

    // Check if attachment already exists on item
    let existing_att_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM attachments WHERE item_id = ? AND sha256 = ?",
            params![item_id, hash_hex],
            |r| r.get(0),
        )
        .optional()?;

    let (att_id, duplicate) = if let Some(id) = existing_att_id {
        (id, true)
    } else {
        conn.execute(
            r#"INSERT INTO attachments (document_id, item_id, path, mime_type, size, sha256, blob_path)
               VALUES (?, ?, ?, ?, ?, ?, ?);"#,
            params![doc_id, item_id, name, mime_type, size, hash_hex, rel_path],
        )?;
        (conn.last_insert_rowid(), false)
    };

    let attachment = get_attachment(conn, att_id)?
        .ok_or_else(|| AppError::NotFound(format!("attachment {att_id}")))?;

    Ok(AttachmentUploadResult {
        attachment,
        duplicate,
        chunk_count: 0,
        warnings: Vec::new(),
    })
}

/// Link an existing filesystem file without copying it into managed storage.
pub fn link_external_attachment(
    conn: &mut Connection,
    item_id: i64,
    path: &Path,
    mime_type: Option<&str>,
) -> Result<Attachment, AppError> {
    if item_id <= 0 {
        return Err(AppError::InvalidInput(
            "item_id must be positive".to_string(),
        ));
    }

    let metadata = fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(AppError::InvalidInput(format!(
            "attachment path is not a file: {:?}",
            path
        )));
    }

    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let sha256 = hex_encode(hasher.finalize());
    let size = metadata.len() as i64;
    let path_string = path.to_string_lossy().into_owned();
    let resolved_mime = mime_type
        .filter(|value| !value.trim().is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| detect_mime_type(&path_string));

    let tx = conn.transaction()?;
    tx.execute(
        r#"INSERT INTO documents (sha256, original_path, current_path, archived)
           VALUES (?, ?, ?, 0)
           ON CONFLICT(sha256) DO NOTHING;"#,
        params![sha256, path_string, path_string],
    )?;
    let document_id: i64 = tx.query_row(
        "SELECT id FROM documents WHERE sha256 = ?",
        params![sha256],
        |row| row.get(0),
    )?;

    let existing_id: Option<i64> = tx
        .query_row(
            "SELECT id FROM attachments WHERE item_id = ? AND sha256 = ?",
            params![item_id, sha256],
            |row| row.get(0),
        )
        .optional()?;
    let attachment_id = if let Some(id) = existing_id {
        id
    } else {
        tx.execute(
            r#"INSERT INTO attachments (document_id, item_id, path, mime_type, size, sha256, blob_path)
               VALUES (?, ?, ?, ?, ?, ?, NULL);"#,
            params![
                document_id,
                item_id,
                path_string,
                resolved_mime,
                size,
                sha256
            ],
        )?;
        tx.last_insert_rowid()
    };

    tx.commit()?;
    get_attachment(conn, attachment_id)?
        .ok_or_else(|| AppError::NotFound(format!("attachment {attachment_id}")))
}

pub fn delete_attachment(
    conn: &mut Connection,
    attachment_dir: &Path,
    id: i64,
) -> Result<bool, AppError> {
    let att =
        get_attachment(conn, id)?.ok_or_else(|| AppError::NotFound(format!("attachment {id}")))?;

    let rows = conn.execute("DELETE FROM attachments WHERE id = ?", params![id])?;
    if rows == 0 {
        return Ok(false);
    }

    // If blob is now unreferenced by any attachment or document, optionally remove
    let count: i64 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM attachments WHERE sha256 = ?) + (SELECT COUNT(*) FROM documents WHERE sha256 = ?)",
        params![att.sha256, att.sha256],
        |r| r.get(0),
    )?;

    if count == 0 {
        if let Some(blob_rel) = &att.blob_path {
            let blob_abs = attachment_dir.join(blob_rel);
            let _ = fs::remove_file(blob_abs);
        }
    }

    Ok(true)
}

pub fn attachment_file_path(
    conn: &Connection,
    attachment_dir: &Path,
    id: i64,
) -> Result<(PathBuf, Attachment), AppError> {
    let att =
        get_attachment(conn, id)?.ok_or_else(|| AppError::NotFound(format!("attachment {id}")))?;

    let file_path = if let Some(blob_rel) = &att.blob_path {
        let abs = attachment_dir.join(blob_rel);
        if abs.exists() {
            abs
        } else {
            PathBuf::from(&att.path)
        }
    } else {
        conn.query_row(
            "SELECT current_path FROM external_files WHERE document_id = ? AND role = 'document_source' AND state <> 'trashed'",
            params![att.document_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&att.path))
    };

    if !file_path.exists() {
        return Err(AppError::NotFound(format!(
            "attachment file {:?} not found on disk",
            file_path
        )));
    }

    Ok((file_path, att))
}

pub fn open_attachment(conn: &Connection, attachment_dir: &Path, id: i64) -> Result<(), AppError> {
    let path = match attachment_file_path(conn, attachment_dir, id) {
        Ok((p, _)) => p,
        Err(_) => {
            let doc_path: Option<String> = conn
                .query_row(
                    "SELECT current_path FROM documents WHERE id = ?",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(dp) = doc_path {
                PathBuf::from(dp)
            } else {
                return Err(AppError::NotFound(format!("attachment or document {id}")));
            }
        }
    };

    #[cfg(target_os = "windows")]
    {
        Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &path.to_string_lossy()])
            .spawn()?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(&path).spawn()?;
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Command::new("xdg-open").arg(&path).spawn()?;
    }

    Ok(())
}

pub fn recover_orphaned_blobs(
    conn: &Connection,
    attachment_dir: &Path,
    apply: bool,
) -> Result<BlobRecoveryReport, AppError> {
    let blobs_dir = attachment_dir.join("blobs");
    let mut candidates = Vec::new();
    let mut removed = Vec::new();

    if !blobs_dir.exists() {
        return Ok(BlobRecoveryReport {
            applied: apply,
            candidates,
            removed,
        });
    }

    for entry in walkdir::WalkDir::new(&blobs_dir).min_depth(3).max_depth(3) {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        if !entry.file_type().is_file() {
            continue;
        }

        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.len() != 64 {
            continue;
        }

        let count: i64 = conn.query_row(
            "SELECT (SELECT COUNT(*) FROM attachments WHERE sha256 = ?) + (SELECT COUNT(*) FROM documents WHERE sha256 = ?)",
            params![file_name, file_name],
            |r| r.get(0),
        ).unwrap_or(1);

        if count == 0 {
            let path_str = entry.path().to_string_lossy().to_string();
            candidates.push(path_str.clone());
            if apply && fs::remove_file(entry.path()).is_ok() {
                removed.push(path_str);
            }
        }
    }

    Ok(BlobRecoveryReport {
        applied: apply,
        candidates,
        removed,
    })
}

pub fn detect_mime_type(path: &str) -> Option<String> {
    let ext = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())?;

    let mime = match ext.as_str() {
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "html" | "htm" => "text/html",
        "epub" => "application/epub+zip",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "doc" => "application/msword",
        "tex" | "latex" => "application/x-tex",
        "json" => "application/json",
        "xml" => "application/xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "bib" | "bibtex" => "application/x-bibtex",
        "ris" => "application/x-research-info-systems",
        _ => "application/octet-stream",
    };
    Some(mime.to_string())
}
