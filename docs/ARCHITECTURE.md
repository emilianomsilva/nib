# Toth Architecture

Toth is a local-first academic reference manager designed around pure-Rust workspace crates, SQLite WAL multi-reader storage, FTS5 BM25 search, embedded Axum HTTP routing, Stdio MCP 2.0 integration, and a typed Svelte 5 frontend available in both browser and standalone Tauri desktop window modes.

```
Desktop App (Tauri Webview) ──┐
Browser UI (Svelte 5) ────────┴──> Rust HTTP API (axum, port 8095) ──┐
CLI (`toth`) ────────────────────────────────────────────────────────┼──> `crates/app` (Domain Logic) ──> SQLite + FTS5
MCP (`toth-mcp` stdio) ──────────────────────────────────────────────┘           │                             (WAL mode, flock)
                                                                                 ├──> `crates/enrich` (7 providers + cache)
                                                                                 ├──> `crates/codec` (BibTeX/RIS/CSL/citations)
                                                                                 ├──> `crates/storage` (schema, migrations, CAS)
                                                                                 └──> `crates/etl` (in-process extraction + chunking)
```

## Ownership Boundaries

| Package | Path | Owns | Must Not Own |
|---|---|---|---|
| `toth-cli` | `crates/cli` | Subcommand parsing, user console formatting, CLI progress indicators | SQL, raw HTTP framing |
| `toth-httpapi` | `crates/httpapi` | Axum routing, DTO serialization, OpenAPI schemas, embedded static assets | Direct SQL or business state |
| `toth-mcp` | `crates/mcp` | JSON-RPC 2.0 Stdio loop, 37 MCP tool definitions and dispatchers | Persistence, network requests |
| `toth-app` | `crates/app` | Domain traits (`Service`), indexing pipeline, search coordination, jobs | UI state, raw SQL queries |
| `toth-storage` | `crates/storage` | SQLite repository, migrations, transaction boundaries, process locks | Provider lookups, ETL parsing |
| `toth-enrich` | `crates/enrich` | 7 academic provider clients, disk cache, cascade engine, diff calculation | Direct SQLite mutations |
| `toth-codec` | `crates/codec` | BibTeX/RIS/CSL-JSON rendering and citation style formatting (APA, MLA, Chicago, ABNT) | Network, persistence |
| `toth-etl` | `crates/etl` | PDF/EPUB/DOCX/HTML/MD/TXT extraction and section-aware text chunking | Database access |
| `toth-proto` | `crates/proto` | Frozen `toth.etl.v1` protobuf definitions | Application features |
| Frontend | `frontend` | Typed Svelte 5 UI, virtualized list, Tauri desktop wrapper | Domain storage ownership |

## Concurrency and Locking Strategy

- **SQLite WAL Mode**: Configured with `PRAGMA journal_mode = WAL;` and `PRAGMA synchronous = NORMAL;`.
- **Multi-Reader Non-Blocking Queries**: Read-only commands (`toth list`, `toth search`, `toth stats`, `toth export`) open the database with `SQLITE_OPEN_READ_ONLY` without acquiring process locks. This allows CLI reads to run concurrently while the GUI/API server is active.
- **Process Flock for Writers**: Mutating operations (ingest, metadata updates, collection modifications) acquire a cross-platform lock (`toth.lock`) to guarantee single-writer safety.

## Deterministic Search Engine

- Built on SQLite **FTS5** with BM25 ranking (`bm25(items_fts)` and `bm25(chunks_fts)`).
- Filter predicates (document type, year range, starred status, tags, collections, author substrings) are evaluated in a single SQL query pass with JOINs, eliminating N+1 roundtrips.
- Supports snippet generation with highlighted match spans.
