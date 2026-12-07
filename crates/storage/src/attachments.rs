use rusqlite::{params, Connection, Row};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

use crate::error::{validate_sha256, StorageError};
use crate::models::{AttachmentInput, AttachmentRecord, OrphanedBlob};

pub fn map_attachment_row(row: &Row) -> Result<AttachmentRecord, rusqlite::Error> {
    Ok(AttachmentRecord {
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

pub const ATTACHMENT_SELECT: &str =
    "id, document_id, path, mime_type, size, sha256, item_id, blob_path";

/// Save blob atomically to `storage_dir/blobs/ab/cd/{sha256}` using CAS deduplication.
pub fn save_attachment_blob<R: Read>(
    storage_dir: &Path,
    mut reader: R,
) -> Result<(String, i64, String), StorageError> {
    if storage_dir.as_os_str().is_empty() {
        return Err(StorageError::Validation(
            "storage_dir cannot be empty".to_string(),
        ));
    }
    fs::create_dir_all(storage_dir)?;

    let temp_file_name = format!("att-upload-{}.tmp", uuid_simple());
    let temp_path = storage_dir.join(&temp_file_name);

    let mut temp_file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&temp_path)?;

    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut total_written: i64 = 0;

    loop {
        let bytes_read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => {
                let _ = fs::remove_file(&temp_path);
                return Err(StorageError::Io(e));
            }
        };

        if let Err(e) = temp_file.write_all(&buffer[..bytes_read]) {
            let _ = fs::remove_file(&temp_path);
            return Err(StorageError::Io(e));
        }

        hasher.update(&buffer[..bytes_read]);
        total_written += bytes_read as i64;
    }

    if let Err(e) = temp_file.sync_all() {
        let _ = fs::remove_file(&temp_path);
        return Err(StorageError::Io(e));
    }
    drop(temp_file);

    let hash_result = hasher.finalize();
    let hash_hex: String = hash_result
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>()
        .to_lowercase();

    let prefix1 = &hash_hex[0..2];
    let prefix2 = &hash_hex[2..4];
    let rel_path = format!("blobs/{}/{}/{}", prefix1, prefix2, hash_hex);
    let dest_path = storage_dir.join(&rel_path);

    if dest_path.exists() {
        let _ = fs::remove_file(&temp_path);
        return Ok((hash_hex, total_written, rel_path));
    }

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)?;
    }

    // Try hard link first (atomic, doesn't overwrite)
    if fs::hard_link(&temp_path, &dest_path).is_ok() {
        let _ = fs::remove_file(&temp_path);
        return Ok((hash_hex, total_written, rel_path));
    }

    // If hard link failed because file already exists
    if dest_path.exists() {
        let _ = fs::remove_file(&temp_path);
        return Ok((hash_hex, total_written, rel_path));
    }

    // Fallback to rename
    if let Err(e) = fs::rename(&temp_path, &dest_path) {
        if dest_path.exists() {
            let _ = fs::remove_file(&temp_path);
            return Ok((hash_hex, total_written, rel_path));
        }
        let _ = fs::remove_file(&temp_path);
        return Err(StorageError::Io(e));
    }

    Ok((hash_hex, total_written, rel_path))
}

fn uuid_simple() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    format!("{}-{}", nanos, pid)
}

pub fn add_attachment(
    conn: &Connection,
    att: &AttachmentInput,
) -> Result<AttachmentRecord, StorageError> {
    validate_sha256(&att.sha256)?;

    conn.execute(
        r#"INSERT INTO attachments (document_id, path, mime_type, size, sha256, item_id, blob_path)
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
        params![
            att.document_id,
            att.path,
            att.mime_type,
            att.size,
            att.sha256,
            att.item_id,
            att.blob_path,
        ],
    )?;

    let id = conn.last_insert_rowid();
    get_attachment(conn, id)?.ok_or_else(|| StorageError::NotFound(format!("attachment {}", id)))
}

pub fn get_attachment(
    conn: &Connection,
    id: i64,
) -> Result<Option<AttachmentRecord>, StorageError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {} FROM attachments WHERE id = ?",
        ATTACHMENT_SELECT
    ))?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_attachment_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn list_attachments(
    conn: &Connection,
    document_id: i64,
) -> Result<Vec<AttachmentRecord>, StorageError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {} FROM attachments WHERE document_id = ? ORDER BY id",
        ATTACHMENT_SELECT
    ))?;
    let rows = stmt.query_map(params![document_id], map_attachment_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn list_attachments_by_item(
    conn: &Connection,
    item_id: i64,
) -> Result<Vec<AttachmentRecord>, StorageError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {} FROM attachments WHERE item_id = ? ORDER BY id",
        ATTACHMENT_SELECT
    ))?;
    let rows = stmt.query_map(params![item_id], map_attachment_row)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn update_attachment(
    conn: &Connection,
    att: &AttachmentRecord,
) -> Result<AttachmentRecord, StorageError> {
    validate_sha256(&att.sha256)?;

    let rows_affected = conn.execute(
        r#"UPDATE attachments SET path = ?, mime_type = ?, size = ?, sha256 = ?, item_id = ?, blob_path = ?
           WHERE id = ?"#,
        params![
            att.path,
            att.mime_type,
            att.size,
            att.sha256,
            att.item_id,
            att.blob_path,
            att.id,
        ],
    )?;

    if rows_affected == 0 {
        return Err(StorageError::NotFound(format!("attachment {}", att.id)));
    }

    get_attachment(conn, att.id)?
        .ok_or_else(|| StorageError::NotFound(format!("attachment {}", att.id)))
}

pub fn delete_attachment(conn: &Connection, id: i64) -> Result<bool, StorageError> {
    let count = conn.execute("DELETE FROM attachments WHERE id = ?", params![id])?;
    Ok(count > 0)
}

pub fn delete_blob_if_unreferenced(
    conn: &Connection,
    storage_dir: &Path,
    blob_path: &str,
    sha256_hex: &str,
) -> Result<bool, StorageError> {
    if storage_dir.as_os_str().is_empty() || blob_path.is_empty() {
        return Ok(false);
    }
    validate_sha256(sha256_hex)?;

    let root = match storage_dir.canonicalize() {
        Ok(p) => p,
        Err(_) => return Ok(false),
    };

    let candidate = match root.join(blob_path).canonicalize() {
        Ok(p) => p,
        Err(_) => return Ok(false),
    };

    // Ensure candidate is inside root
    if !candidate.starts_with(&root) {
        return Err(StorageError::Validation("invalid blob path".to_string()));
    }

    let rel = match candidate.strip_prefix(&root) {
        Ok(p) => p,
        Err(_) => return Err(StorageError::Validation("invalid blob path".to_string())),
    };

    let parts: Vec<&str> = rel.iter().filter_map(|s| s.to_str()).collect();
    if parts.len() != 4
        || parts[0] != "blobs"
        || !parts[1].eq_ignore_ascii_case(&sha256_hex[0..2])
        || !parts[2].eq_ignore_ascii_case(&sha256_hex[2..4])
        || !parts[3].eq_ignore_ascii_case(sha256_hex)
    {
        return Err(StorageError::Validation(
            "invalid content-addressed blob path".to_string(),
        ));
    }

    let references: i64 = conn.query_row(
        "SELECT COUNT(*) FROM attachments WHERE sha256 = ?",
        params![sha256_hex.to_lowercase()],
        |row| row.get(0),
    )?;

    if references != 0 {
        return Ok(false);
    }

    if !blob_matches_sha256(&candidate, sha256_hex)? {
        return Ok(false);
    }

    match fs::remove_file(&candidate) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(StorageError::Io(e)),
    }
}

pub fn find_orphaned_blobs(
    conn: &Connection,
    storage_dir: &Path,
) -> Result<Vec<OrphanedBlob>, StorageError> {
    if storage_dir.as_os_str().is_empty() {
        return Err(StorageError::Validation(
            "storage_dir cannot be empty".to_string(),
        ));
    }

    let root = match storage_dir.canonicalize() {
        Ok(p) => p,
        Err(_) => return Ok(Vec::new()),
    };

    let blobs_root = root.join("blobs");
    if !blobs_root.exists() {
        return Ok(Vec::new());
    }

    let mut candidates = Vec::new();
    walk_blobs(&root, &blobs_root, conn, &mut candidates)?;
    Ok(candidates)
}

fn walk_blobs(
    root: &Path,
    dir: &Path,
    conn: &Connection,
    out: &mut Vec<OrphanedBlob>,
) -> Result<(), StorageError> {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk_blobs(root, &path, conn, out)?;
            } else if path.is_file() {
                if let Ok(rel) = path.strip_prefix(root) {
                    let parts: Vec<&str> = rel.iter().filter_map(|s| s.to_str()).collect();
                    if parts.len() == 4
                        && parts[0] == "blobs"
                        && validate_sha256(parts[3]).is_ok()
                        && parts[1].eq_ignore_ascii_case(&parts[3][0..2])
                        && parts[2].eq_ignore_ascii_case(&parts[3][2..4])
                    {
                        let hash = parts[3].to_lowercase();
                        if blob_matches_sha256(&path, &hash)? {
                            let count: i64 = conn.query_row(
                                "SELECT COUNT(*) FROM attachments WHERE LOWER(sha256) = ?",
                                params![hash],
                                |row| row.get(0),
                            )?;
                            if count == 0 {
                                let size = entry.metadata().map(|m| m.len() as i64).unwrap_or(0);
                                let blob_path = rel.to_string_lossy().replace('\\', "/");
                                out.push(OrphanedBlob {
                                    blob_path,
                                    sha256: hash,
                                    size,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn blob_matches_sha256(path: &Path, expected_hex: &str) -> Result<bool, StorageError> {
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(StorageError::Io(e)),
    };

    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];

    loop {
        let bytes_read = match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(StorageError::Io(e)),
        };
        hasher.update(&buffer[..bytes_read]);
    }

    let actual_hex: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect();

    Ok(actual_hex.eq_ignore_ascii_case(expected_hex))
}
