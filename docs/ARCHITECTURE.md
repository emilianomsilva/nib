# Nib Architecture

Nib is a local-first academic reference manager designed around pure-Rust workspace crates, SQLite WAL multi-reader storage, FTS5 BM25 search, embedded Axum HTTP routing, Stdio MCP 2.0 integration, and a Tauri desktop app (the canonical interface) running the shared Svelte 5 UI.

```
Tauri desktop (webview) ──────────────> Tauri IPC bridge ──┐
Browser UI (Svelte 5, opt-in) ────────> Rust HTTP API (axum, port 8095) ──┼──> `crates/app` (Domain Logic) ──> SQLite + FTS5
CLI (`nib`) ────────────────────────────────────────────────────────────┼──> (WAL mode, flock)
MCP (`nib-mcp` stdio) ──────────────────────────────────────────────────┘          │
                                                                                     ├──> `crates/enrich` (7 providers + cache)
                                                                                     ├──> `crates/codec` (BibTeX/RIS/CSL/citations)
                                                                                     ├──> `crates/storage` (schema, migrations, CAS)
                                                                                     └──> `crates/etl` (in-process extraction + chunking)
```

## Ownership Boundaries

| Package | Path | Owns | Must Not Own |
|---|---|---|---|
| `nib-cli` | `crates/cli` | Subcommand parsing, user console formatting, CLI progress indicators | SQL, raw HTTP framing |
| `nib-httpapi` | `crates/httpapi` | Axum routing, DTO serialization, OpenAPI schemas, embedded static assets | Direct SQL or business state |
| `nib-mcp` | `crates/mcp` | JSON-RPC 2.0 Stdio loop, 38 MCP tool definitions and dispatchers | Persistence, network requests |
| `nib-app` | `crates/app` | Domain traits (`Service`), indexing pipeline, search coordination, jobs, backup snapshots | UI state, raw SQL queries |
| `nib-storage` | `crates/storage` | SQLite repository, migrations, transaction boundaries, process locks | Provider lookups, ETL parsing |
| `nib-enrich` | `crates/enrich` | 7 academic provider clients, disk cache, cascade engine, diff calculation | Direct SQLite mutations |
| `nib-codec` | `crates/codec` | BibTeX/RIS/CSL-JSON rendering and citation style formatting (APA, MLA, Chicago, ABNT) | Network, persistence |
| `nib-etl` | `crates/etl` | PDF/EPUB/DOCX/HTML/MD/TXT extraction and section-aware text chunking | Database access |
| `nib-proto` | `crates/proto` | Frozen `nib.etl.v1` protobuf definitions | Application features |
| `nib-desktop` | `frontend/src-tauri` | Tauri desktop host, direct IPC bridge to `nib-app` | Direct SQLite mutations |
| Frontend | `frontend` | Typed Svelte 5 UI shared by desktop webview and opt-in browser | Domain storage ownership |

## Concurrency and Locking Strategy

- **SQLite WAL Mode**: Configured with `PRAGMA journal_mode = WAL;` and `PRAGMA synchronous = NORMAL;`.
- **Multi-Reader Non-Blocking Queries**: Read-only commands (`nib list`, `nib search`, `nib stats`, `nib export`) open the database with `SQLITE_OPEN_READ_ONLY` without acquiring process locks. This allows CLI reads to run concurrently while the GUI/API server is active.
- **Process Flock for Writers**: Mutating operations (ingest, metadata updates, collection modifications) require the exclusive cross-platform lock (`nib.lock`) to guarantee single-writer safety. `Database::open` / `open_with_lock_path` fail fast with a lock error when another writer (server, desktop, CLI writer, MCP server) holds the flock — they never silently proceed without it.
- **Read-Only Handles Never Write**: Handles opened with `Database::open_readonly` / `ServiceImpl::open_readonly` hold no flock. The application layer enforces this: `ServiceImpl::write_db()` rejects mutating calls on lockless file handles with a version-conflict error (in-memory handles are exempt as single-process test fixtures). Readers that must run concurrently with a writer always use the read-only path plus WAL + `busy_timeout`.

## Cross-Process Observation

- **Database Revision**: The `/database/revision` endpoint reads SQLite's
  `PRAGMA data_version` through the domain service. It is a lightweight signal
  for changes committed by another connection.
- **UI Refresh**: The shared frontend polls the revision about every 750 ms.
  When it changes, the library and active search reload their data. This lets a
  desktop or browser UI reflect a concurrent `nib index` run without taking
  ownership of the CLI's progress state.
- **WAL Safety**: The observer only reads the revision and regular library
  pages; SQLite WAL permits these reads while the indexing writer commits
  batches.

## Restorable Archives

- **Snapshot**: `nib-app` creates a versioned ZIP containing a consistent
  SQLite snapshot, a manifest, and checksummed managed content-addressed blobs.
- **External Files**: Attachments outside the managed blob directory are
  represented by manifest paths only; archive creation does not copy them.
- **Restore**: The CLI validates the archive, schema, checksums, SQLite
  integrity, and expected table counts in a staging directory before acquiring
  the writer lock and replacing the current managed state. Staging and rollback
  keep a failed restore from partially replacing the live database.
- **Adapters**: The HTTP `/backup/export` route and Tauri bridge expose archive
  creation to the UI. Restore remains an explicit CLI operation.

## Deterministic Search Engine

- Built on SQLite **FTS5** with BM25 ranking (`bm25(items_fts)` and `bm25(chunks_fts)`).
- Filter predicates (document type, year range, starred status, tags, collections, author substrings) are evaluated in a single SQL query pass with JOINs, eliminating N+1 roundtrips.
- Supports snippet generation with highlighted match spans.
