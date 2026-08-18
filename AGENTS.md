# Toth — Repository Instructions

Toth is a local-first academic reference manager with high-performance document
extraction, section-aware chunking, deterministic FTS5 search, an embedded Svelte
browser UI & standalone Tauri desktop app, and an MCP server for LLM integration.
No auth, no embedding, no vector search.

Current release status: pure-Rust unified workspace with complete Go parity,
embedded web UI, standalone Tauri desktop application, CLI streaming pagination,
blazing fast FTS5 BM25 search, stats diagnostics, and multi-reader concurrency.

## Architecture

A unified Rust workspace powers all application tiers in process:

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

## Workspace Packages

| Package | Path | Role |
|---|---|---|
| `toth-cli` | `crates/cli` | Unified binary `toth` (`serve`, `mcp`, `index`, `search`, `list`, `stats`, `enrich`, etc.) |
| `toth-httpapi` | `crates/httpapi` | Axum HTTP REST API, embedded static frontend, OpenAPI 3.0 specs |
| `toth-mcp` | `crates/mcp` | JSON-RPC 2.0 Stdio MCP server with 37 academic tools |
| `toth-app` | `crates/app` | Core domain service, indexing pipeline, job queue, search orchestrator |
| `toth-storage` | `crates/storage` | SQLite repository, migrations, keyset queries, process locking |
| `toth-enrich` | `crates/enrich` | 7 metadata providers (OpenAlex, CrossRef, PubMed, S2, DBLP, Google Books, Open Library) |
| `toth-codec` | `crates/codec` | BibTeX, RIS, CSL-JSON parser/renderers; APA/MLA/Chicago/ABNT citation formatters |
| `toth-etl` | `crates/etl` | Multi-format document extraction (PDF, EPUB, DOCX, HTML, TXT, MD) + section-aware chunking |
| `toth-proto` | `crates/proto` | Protobuf/tonic stubs for `toth.etl.v1` |
| Frontend | `frontend` | Typed Svelte 5 browser UI and Tauri desktop application |

## Frozen Contracts

These must never be broken without an explicit additive compatibility plan:

| Contract | Location |
|---|---|
| `ExtractedDocument`, `ExtractOptions`, `EtlError` | `crates/etl/src/lib.rs` |
| `toth.etl.v1` gRPC service + messages | `crates/proto/proto/etl.proto` |
| `CanonicalMetadata` schema | `schemas/canonical-metadata-v1.schema.json` |
| MCP tool names | `crates/mcp/src/tools.rs` |
| HTTP route paths | `crates/httpapi/src/routes/` |

## Architecture Decisions (Locked)

- **No auth** — all endpoints are unauthenticated for local single-user use.
- **No embedding, no vector search** — FTS5 BM25 is the sole deterministic retrieval mechanism.
- **SQLite with WAL multi-reader** — `crates/storage` manages one database per installation. WAL mode allows concurrent read operations (CLI queries, stats, export) while the API server is active.
- **MCP stdio** — JSON-RPC stdio transport for local AI pair programming.
- **Pure Rust Workspace** — All host logic, storage, HTTP routing, and ETL are implemented in Rust.

## Required Verification

```bash
export CARGO_BUILD_JOBS=3
cargo test --workspace
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
cd frontend && npm run check && npm test && npm run build
```
