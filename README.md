# Toth

Toth is a local-first academic reference manager built in Rust, with SQLite/FTS5
storage, deterministic document extraction, a stdio MCP server for LLMs, a rich CLI,
a standalone Tauri desktop application, and an embedded Svelte browser UI. It
deliberately has no authentication, embeddings, vector search, hosted database,
bundled LLM, or HTTP MCP transport.

<p>
  <img src="frontend/public/toth.png" alt="Toth ibis and scroll emblem" width="180" align="right" />
</p>

[![Rust](https://img.shields.io/badge/Rust-1.80%2B-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Svelte](https://img.shields.io/badge/Svelte-5-FF3E00?logo=svelte&logoColor=white)](https://svelte.dev/)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![SQLite](https://img.shields.io/badge/SQLite-FTS5-003B57?logo=sqlite&logoColor=white)](https://sqlite.org/fts5.html)
[![MCP](https://img.shields.io/badge/MCP-stdio-6E56CF)](https://modelcontextprotocol.io/)
[![License](https://img.shields.io/badge/license-AGPL--3.0--or--later-blue)](https://www.gnu.org/licenses/agpl-3.0.html)

<br clear="right" />

## Highlights & Features

- **Pure Rust Unified Architecture**: Fast startup, zero runtime dependencies, low memory footprint.
- **Deterministic FTS5 BM25 Search**: Single-pass indexed search with query highlighting and BM25 ranking across both items and document chunks.
- **Multi-Format Extraction & Chunking**: Section-aware chunking for PDF, EPUB, DOCX, HTML, Markdown, and TXT.
- **Standalone Desktop App & Embedded UI**: Native Tauri desktop window, or lightweight browser access via `toth serve --open`.
- **7 Academic Enrichment Providers**: Automated metadata discovery and preview/apply cascades (OpenAlex, CrossRef, PubMed, Semantic Scholar, DBLP, Google Books, Open Library).
- **Comprehensive CLI**: Includes `toth stats`, keyset/streaming pagination `toth list --all`, `toth search`, and fast directory ingestion `toth index`.
- **MCP 2.0 Stdio Integration**: 37 academic tools for AI pair programming with Claude Desktop, Cursor, and Antigravity.
- **Concurrent Readers**: SQLite WAL multi-reader support allows CLI reads and GUI operations simultaneously.

---

## Desktop Installation (Linux .deb)

Prebuilt binaries and installers for Linux, macOS, and Windows are published on
the [GitHub Releases](https://github.com/emilianomsilva/toth-rs/releases) page.
Alternatively, build or install the standalone Tauri desktop `.deb` package:

```bash
# Build the package
cd frontend && npm run tauri:build:deb

# Install package on Debian / Ubuntu
sudo dpkg -i dist/toth_0.1.0_amd64.deb
```

The Debian package installs:
- `/usr/bin/toth-desktop` — Standalone native desktop application window.
- `/usr/bin/toth` — Headless CLI binary.
- `/usr/bin/toth-mcp` — JSON-RPC Stdio MCP server for LLMs.
- `/usr/share/applications/Toth.desktop` — Desktop entry and application menu icon.

---

## Architecture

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

---

## CLI Usage Guide

### 1. Library Statistics (`toth stats`)
```bash
toth stats
```
Displays total items, documents, chunks, chunked vs. pending/metadata-only count, document type breakdown, file format breakdown, and earliest/latest indexing timeline.

### 2. Directory Indexing (`toth index`)
```bash
# Index directory with chunking and enrichment
toth index ./papers/

# Index metadata only without fulltext chunking
toth index --metadata-only ./papers/

# Fast index skipping online enrichment
toth index --no-enrich ./papers/
```

### 3. Listing & Pagination (`toth list`)
```bash
# Display first page (default 50 items)
toth list

# View next page using keyset cursor
toth list --after 50 --limit 25

# Stream and display all items across all pages
toth list --all
```

### 4. Deterministic Search (`toth search`)
```bash
# Full text and metadata search
toth search "quantum computing"

# Search only items metadata
toth search "superconductivity" --scope items --limit 10
```

### 5. Bibliographic Import & Export (`toth import` / `toth export`)
```bash
# Import BibTeX, RIS, or CSL-JSON
toth import references.bib

# Export entire library to BibTeX
toth export --all --format bibtex > library.bib

# Generate APA / MLA / Chicago citation
toth cite 42 --style apa
```

---

## Local Development

Prerequisites: Rust stable (1.80+), Node.js 20+ / 22+.

```bash
# Verify all tests across Rust crates
export CARGO_BUILD_JOBS=3
cargo test --workspace

# Check formatting and lints
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check

# Test and build frontend
cd frontend
npm run check
npm test
npm run build

# Run local web server with embedded UI
cargo run --release -p toth-cli -- serve --open
```

---

## License

AGPL-3.0-or-later. See [LICENSE](LICENSE) and [THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md).
