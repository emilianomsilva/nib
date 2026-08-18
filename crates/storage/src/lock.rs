use fs2::FileExt;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use crate::error::StorageError;

/// ProcessLock manages an explicit flock on a database lock file.
#[derive(Debug)]
pub struct ProcessLock {
    file: Option<File>,
    path: PathBuf,
}

impl ProcessLock {
    /// Acquire a non-blocking exclusive process lock on `db_path.lock`.
    pub fn acquire(db_path: &Path) -> Result<Self, StorageError> {
        Self::acquire_at(db_path, None)
    }

    /// Acquire a process lock at an explicit lock path or default to `db_path.lock`.
    pub fn acquire_at(
        db_path: &Path,
        configured_lock_path: Option<&Path>,
    ) -> Result<Self, StorageError> {
        let db_str = db_path.to_string_lossy();
        if db_str.is_empty() || db_str == ":memory:" {
            return Ok(Self {
                file: None,
                path: PathBuf::new(),
            });
        }

        let lock_path = match configured_lock_path {
            Some(p) => p.to_path_buf(),
            None => {
                let mut p = db_path.as_os_str().to_os_string();
                p.push(".lock");
                PathBuf::from(p)
            }
        };

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|e| {
                StorageError::Lock(format!("failed to open lock file {:?}: {}", lock_path, e))
            })?;

        match file.try_lock_exclusive() {
            Ok(()) => Ok(Self {
                file: Some(file),
                path: lock_path,
            }),
            Err(e) => Err(StorageError::Lock(format!(
                "database locked by another process (lock file {:?}): {}",
                lock_path, e
            ))),
        }
    }

    /// Returns path to lock file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Releases the process lock.
    pub fn release(&mut self) -> Result<(), StorageError> {
        if let Some(file) = self.file.take() {
            let _ = fs2::FileExt::unlock(&file);
        }
        Ok(())
    }
}

impl Drop for ProcessLock {
    fn drop(&mut self) {
        let _ = self.release();
    }
}
