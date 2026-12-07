use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::indexing_pipeline::{IndexProgressEvent, IndexStats};

const MAX_EVENTS: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexRun {
    pub id: u64,
    pub status: String,
    pub phase: String,
    pub current_path: Option<String>,
    pub total_discovered: usize,
    pub processed_documents: usize,
    pub indexed_documents: usize,
    pub skipped_documents: usize,
    pub ignored_files: usize,
    pub indexed_chunks: usize,
    pub errors: Vec<String>,
    pub events: Vec<String>,
}

pub struct IndexRunHandle {
    state: Mutex<IndexRun>,
    cancel_requested: AtomicBool,
}

impl IndexRunHandle {
    fn new(id: u64) -> Self {
        Self {
            state: Mutex::new(IndexRun {
                id,
                status: "queued".to_string(),
                phase: "queued".to_string(),
                current_path: None,
                total_discovered: 0,
                processed_documents: 0,
                indexed_documents: 0,
                skipped_documents: 0,
                ignored_files: 0,
                indexed_chunks: 0,
                errors: Vec::new(),
                events: vec!["Indexing run queued.".to_string()],
            }),
            cancel_requested: AtomicBool::new(false),
        }
    }

    pub fn snapshot(&self) -> IndexRun {
        self.state.lock().expect("index run state poisoned").clone()
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_requested.load(Ordering::Relaxed)
    }

    pub fn mark_running(&self) {
        let mut state = self.state.lock().expect("index run state poisoned");
        if self.is_cancelled() {
            state.status = "cancelling".to_string();
            state.phase = "cancelling".to_string();
            return;
        }
        state.status = "running".to_string();
        state.phase = "discovering".to_string();
    }

    pub fn request_cancel(&self) {
        self.cancel_requested.store(true, Ordering::Relaxed);
        let mut state = self.state.lock().expect("index run state poisoned");
        if state.status == "queued" || state.status == "running" {
            state.status = "cancelling".to_string();
            state.phase = "cancelling".to_string();
            push_event(&mut state, "Cancellation requested.".to_string());
        }
    }

    pub fn update(&self, event: IndexProgressEvent) {
        let mut state = self.state.lock().expect("index run state poisoned");
        match event {
            IndexProgressEvent::Discovered(count) => {
                state.phase = "discovering".to_string();
                state.total_discovered = count;
                push_event(&mut state, format!("Discovered {count} candidate file(s)."));
            }
            IndexProgressEvent::Skipped(count) => {
                state.skipped_documents = count;
                state.processed_documents = state.indexed_documents + count;
                push_event(
                    &mut state,
                    format!("Skipped {count} already indexed file(s)."),
                );
            }
            IndexProgressEvent::Extracting(path) => {
                state.phase = "extracting".to_string();
                state.current_path = Some(path.to_string_lossy().into_owned());
                push_event(&mut state, format!("Extracting {}", path.display()));
            }
            IndexProgressEvent::Enriching(title) => {
                state.phase = "enriching".to_string();
                state.current_path = Some(title.clone());
                push_event(&mut state, format!("Enriching metadata: {title}"));
            }
            IndexProgressEvent::Error(error) => {
                state.errors.push(error.clone());
                push_event(&mut state, error);
            }
            IndexProgressEvent::BatchedWrite(count) => {
                state.phase = "writing".to_string();
                state.indexed_documents += count;
                state.processed_documents = state.indexed_documents + state.skipped_documents;
                push_event(&mut state, format!("Saved {count} document(s) to SQLite."));
            }
            IndexProgressEvent::Finished(stats) => self.finish_locked(&mut state, stats),
        }
    }

    pub fn finish(&self, stats: IndexStats) {
        let mut state = self.state.lock().expect("index run state poisoned");
        self.finish_locked(&mut state, stats);
    }

    pub fn cancel(&self) {
        let mut state = self.state.lock().expect("index run state poisoned");
        state.status = "cancelled".to_string();
        state.phase = "cancelled".to_string();
        state.current_path = None;
        push_event(&mut state, "Indexing cancelled.".to_string());
    }

    pub fn fail(&self, message: String) {
        let mut state = self.state.lock().expect("index run state poisoned");
        state.status = "failed".to_string();
        state.phase = "failed".to_string();
        state.current_path = None;
        state.errors.push(message.clone());
        push_event(&mut state, format!("Indexing failed: {message}"));
    }

    fn finish_locked(&self, state: &mut IndexRun, stats: IndexStats) {
        state.status = "completed".to_string();
        state.phase = "complete".to_string();
        state.current_path = None;
        state.total_discovered = stats.total_discovered;
        state.indexed_documents = stats.indexed_documents;
        state.skipped_documents = stats.skipped_documents;
        state.ignored_files = stats.ignored_files;
        state.indexed_chunks = stats.indexed_chunks;
        state.processed_documents = stats.indexed_documents + stats.skipped_documents;
        state.errors = stats.errors;
        push_event(
            state,
            format!(
                "Indexing complete: {} indexed, {} skipped.",
                state.indexed_documents, state.skipped_documents
            ),
        );
    }
}

pub struct IndexRunRegistry {
    next_id: AtomicU64,
    runs: Mutex<HashMap<u64, Arc<IndexRunHandle>>>,
}

impl Default for IndexRunRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl IndexRunRegistry {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            runs: Mutex::new(HashMap::new()),
        }
    }

    pub fn create(&self) -> Arc<IndexRunHandle> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let handle = Arc::new(IndexRunHandle::new(id));
        self.runs
            .lock()
            .expect("index run registry poisoned")
            .insert(id, Arc::clone(&handle));
        handle
    }

    pub fn get(&self, id: u64) -> Option<Arc<IndexRunHandle>> {
        self.runs
            .lock()
            .expect("index run registry poisoned")
            .get(&id)
            .cloned()
    }

    pub fn has_active(&self) -> bool {
        self.runs
            .lock()
            .expect("index run registry poisoned")
            .values()
            .any(|handle| {
                matches!(
                    handle.snapshot().status.as_str(),
                    "queued" | "running" | "cancelling"
                )
            })
    }
}

fn push_event(state: &mut IndexRun, event: String) {
    state.events.push(event);
    if state.events.len() > MAX_EVENTS {
        let excess = state.events.len() - MAX_EVENTS;
        state.events.drain(0..excess);
    }
}
