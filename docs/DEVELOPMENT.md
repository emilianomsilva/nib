# Development Guide

Nib is a pure-Rust workspace reference manager with a Tauri desktop app (the canonical interface) and an embedded Svelte 5 browser UI.

## Prerequisites

- **Rust**: stable toolchain (1.80+)
- **Node.js**: 20.19+ or 22.12+ and `npm`

---

## Workspace Structure

```
├── crates/
│   ├── app/        # Domain traits, indexing pipeline, search, jobs, health
│   ├── cli/        # Unified `nib` CLI (serve, mcp, index, search, list, stats)
│   ├── codec/      # BibTeX/RIS/CSL-JSON codecs and citation formatters
│   ├── enrich/     # 7 academic providers (OpenAlex, CrossRef, PubMed, S2, DBLP, Google Books, Open Library)
│   ├── etl/        # Multi-format document parser & section chunker
│   ├── httpapi/    # Axum REST API, OpenAPI 3.0 schemas, embedded static assets
│   ├── mcp/        # JSON-RPC Stdio MCP 2.0 server (38 tools)
│   ├── proto/      # Protobuf/tonic stubs for nib.etl.v1
│   └── storage/    # SQLite repository, migrations, keyset queries, process locking
├── frontend/
│   ├── src/        # Shared Svelte 5 UI
│   └── src-tauri/  # `nib-desktop` Tauri host (canonical interface)
├── schemas/        # Canonical metadata schema v1
└── scripts/        # Build & test scripts (install.sh, rust-e2e.sh, frontend-live-contract.mjs)
```

---

## Building and Running Locally

### 1. Build and Run the Web Server + Embedded UI
```bash
# Build frontend assets and serve them via embedded Axum server
cd frontend && npm run build && cd ..
cargo run --release -p nib-cli -- serve --open
```
The server will start on `http://127.0.0.1:8095` and automatically open your default browser. When launched with `--open`, the server shuts down automatically ~20 seconds after the browser tab closes; without `--open` it stays alive until Ctrl+C.

### 2. Local Install & Update (`scripts/install.sh`)
`scripts/install.sh` performs an incremental `cargo build --release`, installs the
unified `nib` binary plus `nib-mcp`, desktop entry and icons under
`$PREFIX` (default `~/.local`), and re-running it updates an existing
installation in place while preserving user data:

```bash
./scripts/install.sh                 # install or update (prefix ~/.local)
./scripts/install.sh --with-frontend # force a fresh frontend bundle build
./scripts/install.sh --uninstall    # remove the installation (keeps data)
```

### 3. Provider Credentials (`.env`)
Copy `.env.example` to your Nib data directory as `.env` to configure
OpenAlex contact email/API key, Semantic Scholar, PubMed, Google Books, and
Crossref Plus credentials. Process environment variables take precedence
over `.env` values, which take precedence over defaults.

### 4. Directory Ingestion Filtering (`.nib_ignore`)
Drop a gitignore-style `.nib_ignore` manifest in any directory root to
exclude files from `nib index` and browser folder uploads. See `README.md` §6 for the syntax.

---

## Running Verification & Tests

```bash
# Run all workspace unit and integration tests
cargo test --workspace

# Run Clippy checks with zero warnings
cargo clippy --all-targets --all-features -- -D warnings

# Check code formatting
cargo fmt --all -- --check

# Frontend tests & type-checking
cd frontend
npm run check
npm test
```
