# Nib — Repository Instructions

Nib is a local-first academic reference manager with high-performance document extraction, section-aware chunking, deterministic FTS5 search, a Tauri desktop app (canonical interface) and an MCP server for LLM integration. No auth, no embedding, no vector search.

Current release status: pure-Rust unified workspace with complete Go parity, embedded web UI, CLI streaming pagination, blazing fast FTS5 BM25 search, stats diagnostics, multi-reader concurrency, 25 OpenAlex work-type stencils, data-dir `.env` credential loading, `.nib_ignore` gitignore-style directory
filtering, GUI "Enrich all", and a canonical Tauri desktop app that shuts the embedded API server down when its window closes. The browser is available only when explicitly requested via the CLI.

## Architecture

A unified Rust workspace powers all application tiers in process:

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

The Tauri desktop host (`frontend/src-tauri`, crate `nib-desktop`) is a
regular workspace member, so `cargo build --workspace`/`cargo clean` cover it
and all artifacts land in the root `target/`. No `.deb`/`.exe` bundles are
ever produced: the desktop app is installed locally by `scripts/install.sh`
(`--skip-desktop` to omit). Building the crate requires the Linux
webkit2gtk/GTK dev packages (`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev`),
so `cargo test --workspace` needs them too.

The desktop app talks to the domain layer directly: the Svelte webview calls a
single Tauri `bridge` command (`frontend/src-tauri/src/main.rs`) which
dispatches to `nib-app` in-process — no localhost HTTP server is started in
the desktop path. The axum HTTP API exists solely for the opt-in browser mode
(`nib serve`) and external clients.

## Workspace Packages

| Package | Path | Role |
|---|---|---|
| `nib-cli` | `crates/cli` | Unified binary `nib` (`serve`, `mcp`, `index`, `search`, `list`, `stats`, `enrich`, etc.) |
| `nib-httpapi` | `crates/httpapi` | Axum HTTP REST API, embedded static frontend, OpenAPI 3.0 specs |
| `nib-mcp` | `crates/mcp` | JSON-RPC 2.0 Stdio MCP server with 38 academic tools |
| `nib-app` | `crates/app` | Core domain service, indexing pipeline, job queue, search orchestrator |
| `nib-storage` | `crates/storage` | SQLite repository, migrations, keyset queries, process locking |
| `nib-enrich` | `crates/enrich` | 7 metadata providers (OpenAlex, CrossRef, PubMed, S2, DBLP, Google Books, Open Library) |
| `nib-codec` | `crates/codec` | BibTeX, RIS, CSL-JSON parser/renderers; APA/MLA/Chicago/ABNT citation formatters |
| `nib-etl` | `crates/etl` | Multi-format document extraction (PDF, EPUB, DOCX, HTML, TXT, MD) + section-aware chunking |
| `nib-proto` | `crates/proto` | Protobuf/tonic stubs for `nib.etl.v1` |
| `nib-desktop` | `frontend/src-tauri` | Tauri desktop host (workspace member), talks to the in-process domain service over the `bridge` IPC command; no localhost listener |
| Frontend | `frontend` | Typed Svelte 5 UI shared by the Tauri webview and the opt-in browser |

## Frozen Contracts

These must never be broken without an explicit additive compatibility plan:

| Contract | Location |
|---|---|
| `ExtractedDocument`, `ExtractOptions`, `EtlError` | `crates/etl/src/lib.rs` |
| `nib.etl.v1` gRPC service + messages | `crates/proto/proto/etl.proto` |
| `CanonicalMetadata` schema | `schemas/canonical-metadata-v1.schema.json` |
| MCP tool names | `crates/mcp/src/tools.rs` |
| HTTP route paths | `crates/httpapi/src/routes/` |

## Architecture Decisions (Locked)

- **No auth** — all endpoints are unauthenticated for local single-user use.
- **No embedding, no vector search** — FTS5 BM25 is the sole deterministic retrieval mechanism.
- **SQLite with WAL multi-reader** — `crates/storage` manages one database per installation. WAL mode allows concurrent read operations (CLI queries, stats, export) while the API server is active.
- **MCP stdio** — JSON-RPC stdio transport for local AI pair programming.
- **Pure Rust Workspace** — All host logic, storage, HTTP routing, and ETL are implemented in Rust.
- **Tauri desktop is canonical** — the Svelte 5 UI runs in the native Tauri webview and talks to the in-process domain service over a single IPC `bridge` command; no localhost server runs in the desktop path, and the service shuts down when the window closes. The browser is served only when explicitly requested (`nib serve` / `nib serve --open`), via the axum HTTP API.

## Required Verification

```bash
cargo test --workspace
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
cd frontend && npm run check && npm test && npm run build
```
