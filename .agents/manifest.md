# Toth Deployable Release Manifest

Toth is a local-first academic reference manager built as a unified, high-performance Rust workspace.

## Target Runtime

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

## Core Workspace Crates

1. `crates/app`: Core domain traits, indexing pipeline, search coordination, background job worker, health diagnostics.
2. `crates/storage`: SQLite repository, migrations, keyset cursor queries, process locks.
3. `crates/enrich`: 7 academic metadata providers (OpenAlex, CrossRef, PubMed, Semantic Scholar, DBLP, Google Books, Open Library) with SHA-256 disk caching.
4. `crates/codec`: BibTeX, RIS, and CSL-JSON renderers/parsers; APA, MLA, Chicago, and ABNT citation formatters.
5. `crates/etl`: Fast document extraction (PDF, EPUB, DOCX, HTML, Markdown, TXT) and section-aware chunking.
6. `crates/httpapi`: Axum REST API server with OpenAPI 3.0 specs and embedded Svelte static frontend.
7. `crates/mcp`: JSON-RPC 2.0 Stdio MCP server with 37 academic reference tools for LLMs.
8. `crates/cli`: Unified `toth` command line binary (`serve`, `mcp`, `index`, `search`, `list`, `stats`, `enrich`, `export`, etc.).
9. `frontend`: Typed Svelte 5 browser UI with virtualized table, card view, reader mode, and Tauri 2.0 desktop packaging.

## Frozen Contracts

- `ExtractedDocument`, `ExtractOptions`, and `EtlError` in `crates/etl/src/lib.rs`.
- `toth.etl.v1` messages/service in `crates/proto/proto/etl.proto`.
- `schemas/canonical-metadata-v1.schema.json` and schema version 1.
- HTTP route paths and 37 Stdio MCP tool names.

## Verification Checklist

- `cargo test --workspace` — 100% passing across all 9 crates.
- `cargo clippy --all-targets --all-features -- -D warnings` — 0 warnings.
- `cargo fmt --all -- --check` — Clean formatting.
- `cd frontend && npm run check && npm test && npm run build` — Clean Svelte/TypeScript validation.
- `npm run tauri:build:deb` — Generates installable standalone desktop package `dist/toth_0.1.1_amd64.deb`.
