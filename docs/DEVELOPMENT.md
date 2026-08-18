# Development Guide

Toth is a pure-Rust workspace reference manager with an embedded Svelte 5 frontend and a standalone Tauri desktop application.

## Prerequisites

- **Rust**: stable toolchain (1.80+)
- **Node.js**: 20.19+ or 22.12+ and `npm`
- **Linux Packages** (for building desktop Tauri app on Linux): `libwebkit2gtk-4.1-dev`, `build-essential`, `curl`, `wget`, `file`, `libssl-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`

---

## Workspace Structure

```
├── crates/
│   ├── app/        # Domain traits, indexing pipeline, search, jobs, health
│   ├── cli/        # Unified `toth` CLI (serve, mcp, index, search, list, stats)
│   ├── codec/      # BibTeX/RIS/CSL-JSON codecs and citation formatters
│   ├── enrich/     # 7 academic providers (OpenAlex, CrossRef, PubMed, S2, DBLP, Google Books, Open Library)
│   ├── etl/        # Multi-format document parser & section chunker
│   ├── httpapi/    # Axum REST API, OpenAPI 3.0 schemas, embedded static assets
│   ├── mcp/        # JSON-RPC Stdio MCP 2.0 server (37 tools)
│   ├── proto/      # Protobuf/tonic stubs for toth.etl.v1
│   └── storage/    # SQLite repository, migrations, keyset queries, process locking
├── frontend/       # Svelte 5 single-page application & Tauri 2.0 configuration
├── schemas/        # Canonical metadata schema v1
└── scripts/        # Build & test scripts (build-deb.sh, rust-e2e.sh)
```

---

## Building and Running Locally

### 1. Build and Run the Web Server + Embedded UI
```bash
# Build frontend assets and serve them via embedded Axum server
cd frontend && npm run build && cd ..
cargo run --release -p toth-cli -- serve --open
```
The server will start on `http://127.0.0.1:8095` and automatically open your default browser.

### 2. Run the Standalone Tauri Desktop App
```bash
cd frontend
npm run tauri:dev
```

### 3. Build the Standalone Debian Package
```bash
cd frontend
npm run tauri:build:deb
```
The generated `.deb` package is located at `dist/toth_0.1.1_amd64.deb`.

---

## Running Verification & Tests

```bash
# Run all workspace unit and integration tests
export CARGO_BUILD_JOBS=3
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
