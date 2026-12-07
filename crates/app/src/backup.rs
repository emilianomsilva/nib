use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use nib_storage::ProcessLock;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::AppError;

pub const BACKUP_FORMAT: &str = "nib-backup";
pub const BACKUP_VERSION: u32 = 1;
const DATABASE_ENTRY: &str = "database.sqlite";
const EXTERNAL_FILES_ENTRY: &str = "external-files.json";
const MANIFEST_ENTRY: &str = "manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub format: String,
    pub version: u32,
    pub created_at: String,
    pub schema_version: i64,
    pub table_counts: BTreeMap<String, u64>,
    pub external_file_count: u64,
    pub files: Vec<BackupFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// Creates a self-contained archive while keeping externally linked files as metadata only.
pub fn create_archive(conn: &Connection, attachment_dir: &Path) -> Result<Vec<u8>, AppError> {
    let snapshot_path = unique_path("nib-backup", "sqlite");
    let result = create_archive_at(conn, attachment_dir, &snapshot_path);
    let _ = fs::remove_file(&snapshot_path);
    result
}

/// Writes a self-contained archive to disk and returns its manifest.
pub fn write_archive(
    conn: &Connection,
    attachment_dir: &Path,
    output: &Path,
) -> Result<BackupManifest, AppError> {
    let bytes = create_archive(conn, attachment_dir)?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(output, &bytes)?;
    read_manifest_from_bytes(&bytes)
}

/// Restores an archive after validating its manifest, hashes, SQLite integrity, and paths.
pub fn restore_archive(
    archive_path: &Path,
    database_path: &Path,
    attachment_dir: &Path,
    lock_path: &Path,
    confirm: bool,
) -> Result<BackupManifest, AppError> {
    if !confirm {
        return Err(AppError::ConfirmationRequired);
    }

    let bytes = fs::read(archive_path)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| AppError::Other(format!("invalid backup archive: {error}")))?;
    let manifest = read_manifest(&mut archive)?;
    validate_manifest(&manifest)?;

    let database_parent = database_path.parent().ok_or_else(|| {
        AppError::InvalidInput(format!("database path has no parent: {database_path:?}"))
    })?;
    fs::create_dir_all(database_parent)?;
    if let Some(parent) = lock_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = attachment_dir.parent() {
        fs::create_dir_all(parent)?;
    }

    let staging_dir = unique_directory(database_parent, "nib-restore")?;
    let staging_database = staging_dir.join(DATABASE_ENTRY);
    let staging_external = staging_dir.join(EXTERNAL_FILES_ENTRY);
    let staging_attachments = staging_dir.join("attachments");
    fs::create_dir_all(&staging_attachments)?;

    let result = restore_into_staging(
        &mut archive,
        &manifest,
        &staging_database,
        &staging_external,
        &staging_attachments,
    )
    .and_then(|()| validate_staged_database(&staging_database, &manifest.table_counts))
    .and_then(|()| {
        let _lock = ProcessLock::acquire_at(database_path, Some(lock_path))?;
        replace_live_files(
            database_path,
            attachment_dir,
            &staging_database,
            &staging_attachments,
        )
    });

    let _ = fs::remove_dir_all(&staging_dir);
    result.map(|()| manifest)
}

fn create_archive_at(
    conn: &Connection,
    attachment_dir: &Path,
    snapshot_path: &Path,
) -> Result<Vec<u8>, AppError> {
    conn.execute(
        "VACUUM INTO ?1",
        params![snapshot_path.to_string_lossy().to_string()],
    )?;

    let external_files = external_file_manifest(conn)?;
    let external_bytes = serde_json::to_vec_pretty(&external_files)?;
    let mut files = vec![
        archive_file_from_path(DATABASE_ENTRY, snapshot_path)?,
        archive_file_from_bytes(EXTERNAL_FILES_ENTRY, &external_bytes),
    ];
    let managed_files = managed_files(attachment_dir)?;
    for (archive_path, path) in &managed_files {
        files.push(archive_file_from_path(archive_path, path)?);
    }

    let manifest = BackupManifest {
        format: BACKUP_FORMAT.to_string(),
        version: BACKUP_VERSION,
        created_at: unix_timestamp(),
        schema_version: conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?,
        table_counts: table_counts(conn)?,
        external_file_count: external_files
            .as_array()
            .map_or(0, |entries| entries.len() as u64),
        files,
    };

    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
    start_file(&mut writer, MANIFEST_ENTRY, options)?;
    writer.write_all(&manifest_bytes)?;
    add_file(&mut writer, DATABASE_ENTRY, snapshot_path, options)?;
    start_file(&mut writer, EXTERNAL_FILES_ENTRY, options)?;
    writer.write_all(&external_bytes)?;
    for (archive_path, path) in managed_files {
        add_file(&mut writer, &archive_path, &path, options)?;
    }

    writer
        .finish()
        .map(|cursor| cursor.into_inner())
        .map_err(|error| AppError::Other(format!("could not finish backup archive: {error}")))
}

fn restore_into_staging(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    manifest: &BackupManifest,
    staging_database: &Path,
    staging_external: &Path,
    staging_attachments: &Path,
) -> Result<(), AppError> {
    let mut seen = HashSet::new();
    for file in &manifest.files {
        if !seen.insert(file.path.clone()) {
            return Err(AppError::InvalidInput(format!(
                "backup manifest contains duplicate file: {}",
                file.path
            )));
        }
        let relative = safe_relative_path(&file.path)?;
        let destination = if file.path == DATABASE_ENTRY {
            staging_database.to_path_buf()
        } else if file.path == EXTERNAL_FILES_ENTRY {
            staging_external.to_path_buf()
        } else if let Some(path) = file.path.strip_prefix("attachments/") {
            staging_attachments.join(safe_relative_path(path)?)
        } else {
            return Err(AppError::InvalidInput(format!(
                "unsupported backup entry: {}",
                relative.display()
            )));
        };
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        copy_zip_entry(archive, &file.path, &destination)?;
        let actual_size = fs::metadata(&destination)?.len();
        let actual_hash = sha256_file(&destination)?;
        if actual_size != file.size || actual_hash != file.sha256 {
            return Err(AppError::InvalidInput(format!(
                "backup integrity check failed for {}",
                file.path
            )));
        }
    }

    if !seen.contains(DATABASE_ENTRY) || !seen.contains(EXTERNAL_FILES_ENTRY) {
        return Err(AppError::InvalidInput(
            "backup manifest is missing the database or external-file manifest".to_string(),
        ));
    }
    let external_bytes = fs::read(staging_external)?;
    let external_manifest: Value = serde_json::from_slice(&external_bytes)?;
    let external_count = external_manifest
        .as_array()
        .map_or(0, |entries| entries.len()) as u64;
    if external_count != manifest.external_file_count {
        return Err(AppError::InvalidInput(
            "external-file manifest count does not match the backup manifest".to_string(),
        ));
    }
    Ok(())
}

fn validate_staged_database(
    path: &Path,
    expected_counts: &BTreeMap<String, u64>,
) -> Result<(), AppError> {
    let conn = Connection::open(path)?;
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(AppError::InvalidInput(format!(
            "restored SQLite integrity check failed: {integrity}"
        )));
    }
    let schema_present: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
        [],
        |row| row.get(0),
    )?;
    if schema_present != 1 {
        return Err(AppError::InvalidInput(
            "restored archive does not contain a Nib schema".to_string(),
        ));
    }
    let actual_counts = table_counts(&conn)?;
    if &actual_counts != expected_counts {
        return Err(AppError::InvalidInput(
            "restored SQLite table counts do not match the backup manifest".to_string(),
        ));
    }
    Ok(())
}

fn replace_live_files(
    database_path: &Path,
    attachment_dir: &Path,
    staged_database: &Path,
    staged_attachments: &Path,
) -> Result<(), AppError> {
    let token = unique_token();
    let database_backup = database_path.with_file_name(format!(
        ".{}.restore-backup-{token}",
        database_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("nib.db")
    ));
    let attachment_backup = attachment_dir.with_file_name(format!(
        ".{}.restore-backup-{token}",
        attachment_dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("attachments")
    ));

    let had_database = database_path.exists();
    let had_attachments = attachment_dir.exists();
    if had_database {
        fs::rename(database_path, &database_backup)?;
    }
    if had_attachments {
        if let Err(error) = fs::rename(attachment_dir, &attachment_backup) {
            if had_database {
                let _ = fs::rename(&database_backup, database_path);
            }
            return Err(error.into());
        }
    }

    let replacement = (|| -> Result<(), AppError> {
        fs::rename(staged_database, database_path)?;
        fs::rename(staged_attachments, attachment_dir)?;
        Ok(())
    })();

    if let Err(error) = replacement {
        let _ = fs::remove_file(database_path);
        let _ = fs::remove_dir_all(attachment_dir);
        if had_database {
            let _ = fs::rename(&database_backup, database_path);
        }
        if had_attachments {
            let _ = fs::rename(&attachment_backup, attachment_dir);
        }
        return Err(error);
    }

    if had_database {
        let _ = fs::remove_file(database_backup);
    }
    if had_attachments {
        let _ = fs::remove_dir_all(attachment_backup);
    }
    Ok(())
}

fn validate_manifest(manifest: &BackupManifest) -> Result<(), AppError> {
    if manifest.format != BACKUP_FORMAT || manifest.version != BACKUP_VERSION {
        return Err(AppError::InvalidInput(format!(
            "unsupported backup format {} version {}",
            manifest.format, manifest.version
        )));
    }
    if manifest.files.is_empty() {
        return Err(AppError::InvalidInput(
            "backup manifest contains no files".to_string(),
        ));
    }
    for file in &manifest.files {
        safe_relative_path(&file.path)?;
        if file.sha256.len() != 64 || !file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(AppError::InvalidInput(format!(
                "invalid SHA-256 in backup manifest for {}",
                file.path
            )));
        }
    }
    Ok(())
}

fn read_manifest(archive: &mut ZipArchive<Cursor<Vec<u8>>>) -> Result<BackupManifest, AppError> {
    let mut entry = archive
        .by_name(MANIFEST_ENTRY)
        .map_err(|error| AppError::InvalidInput(format!("backup manifest is missing: {error}")))?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn read_manifest_from_bytes(bytes: &[u8]) -> Result<BackupManifest, AppError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes.to_vec()))
        .map_err(|error| AppError::Other(format!("invalid backup archive: {error}")))?;
    read_manifest(&mut archive)
}

fn copy_zip_entry(
    archive: &mut ZipArchive<Cursor<Vec<u8>>>,
    name: &str,
    destination: &Path,
) -> Result<(), AppError> {
    let mut entry = archive.by_name(name).map_err(|error| {
        AppError::InvalidInput(format!("backup entry is missing: {name}: {error}"))
    })?;
    if entry.is_dir() {
        return Err(AppError::InvalidInput(format!(
            "backup entry is a directory: {name}"
        )));
    }
    let mut output = File::create(destination)?;
    io::copy(&mut entry, &mut output)?;
    output.sync_all()?;
    Ok(())
}

fn add_file(
    writer: &mut ZipWriter<Cursor<Vec<u8>>>,
    archive_path: &str,
    source_path: &Path,
    options: SimpleFileOptions,
) -> Result<(), AppError> {
    start_file(writer, archive_path, options)?;
    let mut source = File::open(source_path)?;
    io::copy(&mut source, writer)?;
    Ok(())
}

fn start_file(
    writer: &mut ZipWriter<Cursor<Vec<u8>>>,
    archive_path: &str,
    options: SimpleFileOptions,
) -> Result<(), AppError> {
    writer.start_file(archive_path, options).map_err(|error| {
        AppError::Other(format!("could not add {archive_path} to backup: {error}"))
    })
}

fn managed_files(attachment_dir: &Path) -> Result<Vec<(String, PathBuf)>, AppError> {
    if !attachment_dir.exists() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in WalkDir::new(attachment_dir)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let relative = entry.path().strip_prefix(attachment_dir).map_err(|error| {
            AppError::Other(format!("managed attachment path is invalid: {error}"))
        })?;
        let relative = path_to_archive_string(relative)?;
        files.push((
            format!("attachments/{relative}"),
            entry.path().to_path_buf(),
        ));
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(files)
}

fn external_file_manifest(conn: &Connection) -> Result<Value, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, document_id, role, original_path, current_path, sha256, size, mtime_ns, path_version, state, created_at, updated_at FROM external_files ORDER BY id",
    )?;
    let rows = stmt.query_map([], |row| {
        let mut object = Map::new();
        object.insert("id".to_string(), Value::from(row.get::<_, i64>(0)?));
        object.insert(
            "document_id".to_string(),
            Value::from(row.get::<_, i64>(1)?),
        );
        object.insert("role".to_string(), Value::from(row.get::<_, String>(2)?));
        object.insert(
            "original_path".to_string(),
            Value::from(row.get::<_, String>(3)?),
        );
        object.insert(
            "current_path".to_string(),
            Value::from(row.get::<_, String>(4)?),
        );
        object.insert("sha256".to_string(), Value::from(row.get::<_, String>(5)?));
        object.insert("size".to_string(), Value::from(row.get::<_, i64>(6)?));
        object.insert("mtime_ns".to_string(), Value::from(row.get::<_, i64>(7)?));
        object.insert(
            "path_version".to_string(),
            Value::from(row.get::<_, i64>(8)?),
        );
        object.insert("state".to_string(), Value::from(row.get::<_, String>(9)?));
        object.insert(
            "created_at".to_string(),
            Value::from(row.get::<_, String>(10)?),
        );
        object.insert(
            "updated_at".to_string(),
            Value::from(row.get::<_, String>(11)?),
        );
        Ok(Value::Object(object))
    })?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row?);
    }
    Ok(Value::Array(entries))
}

fn table_counts(conn: &Connection) -> Result<BTreeMap<String, u64>, AppError> {
    const TABLES: &[&str] = &[
        "documents",
        "metadata",
        "attachments",
        "revisions",
        "chunks",
        "library_items",
        "collections",
        "item_collections",
        "tags",
        "item_tags",
        "notes",
        "annotations",
        "citation_edges",
        "jobs",
        "items_fts",
        "chunks_fts",
        "enrichment_runs",
        "saved_searches",
        "document_processing",
        "external_files",
        "filename_proposals",
        "duplicate_reviews",
        "file_operation_journal",
    ];
    let mut counts = BTreeMap::new();
    for table in TABLES {
        let count: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })?;
        counts.insert((*table).to_string(), count.max(0) as u64);
    }
    Ok(counts)
}

fn archive_file_from_path(path: &str, source: &Path) -> Result<BackupFile, AppError> {
    Ok(BackupFile {
        path: path.to_string(),
        size: fs::metadata(source)?.len(),
        sha256: sha256_file(source)?,
    })
}

fn archive_file_from_bytes(path: &str, bytes: &[u8]) -> BackupFile {
    BackupFile {
        path: path.to_string(),
        size: bytes.len() as u64,
        sha256: sha256_bytes(bytes),
    }
}

fn sha256_file(path: &Path) -> Result<String, AppError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn safe_relative_path(path: &str) -> Result<PathBuf, AppError> {
    let mut result = PathBuf::new();
    for component in Path::new(path).components() {
        match component {
            Component::Normal(value) => result.push(value),
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) | Component::ParentDir => {
                return Err(AppError::InvalidInput(format!(
                    "unsafe path in backup archive: {path}"
                )))
            }
        }
    }
    if result.as_os_str().is_empty() {
        return Err(AppError::InvalidInput(
            "empty path in backup archive".to_string(),
        ));
    }
    Ok(result)
}

fn path_to_archive_string(path: &Path) -> Result<String, AppError> {
    let relative = safe_relative_path(&path.to_string_lossy())?;
    Ok(relative.to_string_lossy().replace('\\', "/"))
}

fn unique_path(prefix: &str, extension: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("{prefix}-{}-{prefix}.{extension}", unique_token()));
    path
}

fn unique_directory(parent: &Path, prefix: &str) -> Result<PathBuf, AppError> {
    let path = parent.join(format!(".{prefix}-{}", unique_token()));
    fs::create_dir(&path)?;
    Ok(path)
}

fn unique_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("{}-{nanos}", std::process::id())
}

fn unix_timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nib_storage::Database;
    use tempfile::tempdir;

    #[test]
    fn archive_round_trip_restores_chunks_and_managed_files() {
        let workspace = tempdir().expect("workspace");
        let attachment_dir = workspace.path().join("attachments");
        fs::create_dir_all(attachment_dir.join("aa")).expect("attachments");
        fs::write(attachment_dir.join("aa/blob.bin"), b"managed blob").expect("blob");

        let mut database = Database::open_in_memory().expect("database");
        database
            .conn_mut()
            .execute(
                "INSERT INTO documents(id, sha256, original_path, current_path) VALUES (1, ?, ?, ?)",
                params!["a".repeat(64), "/external/paper.pdf", "/external/paper.pdf"],
            )
            .expect("document");
        database
            .conn_mut()
            .execute(
                "INSERT INTO library_items(id, sha256, document_type, title) VALUES (1, ?, 'article', 'Paper')",
                params!["a".repeat(64)],
            )
            .expect("item");
        database
            .conn_mut()
            .execute(
                "INSERT INTO revisions(id, document_id, extractor_version, source_hash, active) VALUES (1, 1, 'test', ?, 1)",
                params!["b".repeat(64)],
            )
            .expect("revision");
        database
            .conn_mut()
            .execute(
                "INSERT INTO chunks(id, revision_id, ordinal, text, kind) VALUES (1, 1, 0, 'full text', 'paragraph')",
                [],
            )
            .expect("chunk");

        let archive_path = workspace.path().join("library.nib");
        let manifest =
            write_archive(database.conn(), &attachment_dir, &archive_path).expect("archive");
        assert_eq!(manifest.table_counts["chunks"], 1);
        assert_eq!(manifest.files.len(), 3);

        let restored_db = workspace.path().join("restored/nib.db");
        let restored_attachments = workspace.path().join("restored/attachments");
        let lock_path = workspace.path().join("restored/nib.lock");
        let restored = restore_archive(
            &archive_path,
            &restored_db,
            &restored_attachments,
            &lock_path,
            true,
        )
        .expect("restore");
        assert_eq!(restored.table_counts["chunks"], 1);
        assert_eq!(
            fs::read(restored_attachments.join("aa/blob.bin")).unwrap(),
            b"managed blob"
        );

        let restored_connection = Connection::open(restored_db).expect("restored database");
        let text: String = restored_connection
            .query_row("SELECT text FROM chunks WHERE id = 1", [], |row| row.get(0))
            .expect("chunk query");
        assert_eq!(text, "full text");
    }
}
