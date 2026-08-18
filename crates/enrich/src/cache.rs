use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const CACHE_TTL: Duration = Duration::from_secs(30 * 24 * 3600); // 30 days

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedResponse {
    pub body: String,
    pub status: u16,
    pub timestamp: SystemTime,
}

/// Cache manages file-based or in-memory responses for enrichment requests.
#[derive(Debug, Clone)]
pub struct DiskCache {
    dir: Option<PathBuf>,
    in_memory: Arc<RwLock<HashMap<String, CachedResponse>>>,
    use_memory: bool,
}

impl DiskCache {
    /// Create a new cache. If dir is None or empty path, acts as an in-memory cache.
    pub fn new(dir: Option<PathBuf>) -> Self {
        let (dir_buf, use_memory) = match dir {
            Some(ref d) if !d.as_os_str().is_empty() => {
                let api_dir = d.join("api");
                let _ = fs::create_dir_all(&api_dir);
                (Some(d.clone()), false)
            }
            _ => (None, true),
        };

        Self {
            dir: dir_buf,
            in_memory: Arc::new(RwLock::new(HashMap::new())),
            use_memory,
        }
    }

    /// Create an in-memory cache explicitly (useful for tests).
    pub fn new_in_memory() -> Self {
        Self::new(None)
    }

    /// Derives a deterministic SHA-256 cache key from a fully normalized request URL.
    pub fn key(&self, url: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(url.as_bytes());
        let result = hasher.finalize();
        let mut key = String::with_capacity(64);
        for b in result {
            use std::fmt::Write;
            let _ = write!(&mut key, "{:02x}", b);
        }
        key
    }

    fn file_path(&self, url: &str) -> Option<PathBuf> {
        self.dir
            .as_ref()
            .map(|d| d.join("api").join(format!("{}.json", self.key(url))))
    }

    /// Returns the cached response if present and not expired (30-day TTL).
    pub fn get(&self, url: &str) -> Option<CachedResponse> {
        if self.use_memory {
            let mem = self.in_memory.read().unwrap();
            if let Some(item) = mem.get(url) {
                if let Ok(elapsed) = SystemTime::now().duration_since(item.timestamp) {
                    if elapsed <= CACHE_TTL {
                        return Some(item.clone());
                    }
                }
            }
            return None;
        }

        let path = self.file_path(url)?;
        if let Ok(meta) = fs::metadata(&path) {
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            if let Ok(elapsed) = SystemTime::now().duration_since(modified) {
                if elapsed > CACHE_TTL {
                    return None;
                }
            }

            if let Ok(content) = fs::read_to_string(&path) {
                if content == "__NOT_FOUND__" {
                    return Some(CachedResponse {
                        body: String::new(),
                        status: 404,
                        timestamp: modified,
                    });
                }
                return Some(CachedResponse {
                    body: content,
                    status: 200,
                    timestamp: modified,
                });
            }
        }

        None
    }

    /// Put caches a response. Status 200 (success) and 404 (negative response) are cached.
    /// Transient errors (5xx, 429, network errors) are NOT cached.
    pub fn put(&self, url: &str, body: &str, status: u16) {
        if status != 200 && status != 404 {
            return;
        }

        if self.use_memory {
            let mut mem = self.in_memory.write().unwrap();
            mem.insert(
                url.to_string(),
                CachedResponse {
                    body: body.to_string(),
                    status,
                    timestamp: SystemTime::now(),
                },
            );
            return;
        }

        if let Some(path) = self.file_path(url) {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let tmp_path = format!("{}.tmp", path.display());
            let content = if status == 404 { "__NOT_FOUND__" } else { body };

            if fs::write(&tmp_path, content.as_bytes()).is_ok() {
                let _ = fs::rename(&tmp_path, &path);
            }
        }
    }
}
