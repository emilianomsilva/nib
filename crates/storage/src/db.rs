use rusqlite::Connection;
use std::path::Path;

use crate::error::StorageError;
use crate::lock::ProcessLock;
use crate::migrations::migrate;
use crate::repository::{StorageReader, StorageRepository};

pub struct Database {
    conn: Connection,
    lock: Option<ProcessLock>,
    path: String,
}

impl Database {
    /// Open SQLite database at path with process flock and perform migrations.
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        Self::open_with_lock_path(path, None)
    }

    /// Open SQLite database in read-only mode without acquiring an exclusive flock.
    /// This allows concurrent read access while a writer or server holds the lock.
    pub fn open_readonly(path: &Path) -> Result<Self, StorageError> {
        let flags =
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI;
        let conn = Connection::open_with_flags(path, flags)?;
        let _ = conn.busy_timeout(std::time::Duration::from_millis(5000));
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        let _ = conn.pragma_update(None, "cache_size", -64000);

        Ok(Self {
            conn,
            lock: None,
            path: path.to_string_lossy().to_string(),
        })
    }

    /// Open in-memory SQLite database (used for testing or transient sessions).
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let mut conn = Connection::open_in_memory()?;
        Self::configure_pragmas(&conn)?;
        migrate(&mut conn)?;

        Ok(Self {
            conn,
            lock: None,
            path: ":memory:".to_string(),
        })
    }

    /// Open SQLite database with optional explicit lock file path.
    ///
    /// Writers must hold the exclusive process lock: if another Nib process
    /// (server/desktop/CLI writer) owns the lock file this returns
    /// [`StorageError::Lock`] instead of silently proceeding. Readers that
    /// must run concurrently with a writer should use [`Self::open_readonly`],
    /// which never acquires the flock and relies on WAL + `busy_timeout`.
    pub fn open_with_lock_path(
        path: &Path,
        lock_path: Option<&Path>,
    ) -> Result<Self, StorageError> {
        let lock = Some(ProcessLock::acquire_at(path, lock_path)?);
        let mut conn = Connection::open(path)?;
        Self::configure_pragmas(&conn)?;
        migrate(&mut conn)?;

        Ok(Self {
            conn,
            lock,
            path: path.to_string_lossy().to_string(),
        })
    }

    /// Configure performance and integrity PRAGMAs.
    fn configure_pragmas(conn: &Connection) -> Result<(), StorageError> {
        let _: Result<String, _> =
            conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0));
        let _: Result<i64, _> =
            conn.query_row("PRAGMA mmap_size = 268435456", [], |row| row.get(0));
        let _ = conn.busy_timeout(std::time::Duration::from_millis(5000));
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "cache_size", -64000)?;
        Ok(())
    }

    /// Get mutable reference to underlying SQLite connection.
    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Get reference to underlying SQLite connection.
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Get reference to active process lock if held.
    pub fn lock(&self) -> Option<&ProcessLock> {
        self.lock.as_ref()
    }

    /// Whether this handle owns the writer flock.
    pub fn has_lock(&self) -> bool {
        self.lock.is_some()
    }

    /// Whether this is a transient in-memory database (tests/benchmarks).
    pub fn is_memory(&self) -> bool {
        self.path == ":memory:"
    }

    /// Database file path.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Create a mutable repository wrapper.
    pub fn repository(&mut self) -> StorageRepository<'_> {
        StorageRepository::new(&mut self.conn)
    }

    /// Create a read-only repository reader.
    pub fn reader(&self) -> StorageReader<'_> {
        StorageReader::new(&self.conn)
    }
}
