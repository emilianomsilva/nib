# Nib

<p align="center">
  <img src="packaging/icons/nib.png" alt="Nib app icon — ibis and scroll emblem" width="160" />
</p>

<p align="center">
  <strong>Local-first academic reference manager</strong> — pure Rust, SQLite/FTS5, Tauri desktop, MCP for LLMs.
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.80%2B-000000?logo=rust&logoColor=white" alt="Rust" /></a>
  <a href="https://tauri.app/"><img src="https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri&logoColor=white" alt="Tauri" /></a>
  <a href="https://svelte.dev/"><img src="https://img.shields.io/badge/Svelte-5-FF3E00?logo=svelte&logoColor=white" alt="Svelte" /></a>
  <a href="https://sqlite.org/fts5.html"><img src="https://img.shields.io/badge/SQLite-FTS5-003B57?logo=sqlite&logoColor=white" alt="SQLite" /></a>
  <a href="https://tokio.rs/"><img src="https://img.shields.io/badge/Tokio-async-000000?logo=rust&logoColor=white" alt="Tokio" /></a>
  <a href="https://modelcontextprotocol.io/"><img src="https://img.shields.io/badge/MCP-stdio-6E56CF" alt="MCP" /></a>
  <a href="https://www.gnu.org/licenses/agpl-3.0.html"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-blue" alt="License" /></a>
</p>

Nib is a local-first academic reference manager built in Rust, with SQLite/FTS5
storage, deterministic document extraction, a stdio MCP server for LLMs, a rich CLI,
and a Tauri desktop app (the canonical interface) that runs the Svelte 5 UI in a
native webview. It deliberately has no authentication, embeddings, vector search,
hosted database, bundled LLM, or HTTP MCP transport.

## Highlights & Features

- **Pure Rust Unified Architecture**: Fast startup, zero runtime dependencies, low memory footprint.
- **Deterministic FTS5 BM25 Search**: Single-pass indexed search with query highlighting and BM25 ranking across both items and document chunks.
- **Multi-Format Extraction & Chunking**: Section-aware chunking for PDF, EPUB, DOCX, HTML, Markdown, and TXT.
- **Tauri Desktop Canonical UI**: The Svelte 5 web application runs in the native Tauri webview and calls the in-process Rust service directly over Tauri IPC — no localhost server runs in the desktop path. The browser is served only when explicitly requested (`nib serve` / `nib serve --open`).
- **7 Academic Enrichment Providers**: Automated metadata discovery and preview/apply cascades (OpenAlex, CrossRef, PubMed, Semantic Scholar, DBLP, Google Books, Open Library), including one-click "Enrich all" from the GUI.
- **Comprehensive CLI**: Includes `nib stats`, keyset/streaming pagination `nib list --all`, `nib search`, and fast directory ingestion `nib index`.
- **Live Cross-Process Refresh**: The desktop and browser UIs observe committed changes made by a concurrent CLI indexing run and refresh library/search data automatically.
- **Restorable Archives**: Versioned ZIP archives include the SQLite database and managed attachment blobs, while external attachment paths remain manifest-only.
- **MCP 2.0 Stdio Integration**: 38 academic tools for AI pair programming with Claude Desktop, Cursor, and Antigravity.
- **Concurrent Readers**: SQLite WAL multi-reader support allows CLI reads and GUI operations simultaneously.

---

## Installation (Linux)

Prebuilt binaries for Linux, macOS, and Windows are published on
the [GitHub Releases](https://github.com/emilianosilva/nib/releases) page.
Binary compilation happens in CI only — no local package build is required.

For a local, incremental build and user-space installation/update (no `.deb`,
no `.exe`, no bundles), use the installer script:

```bash
./scripts/install.sh                          # installs to ~/.local (nib-desktop + nib + nib-mcp)
./scripts/install.sh --prefix /opt/nib       # custom prefix
./scripts/install.sh --with-frontend          # force a fresh frontend bundle build
./scripts/install.sh --skip-desktop           # skip the Tauri desktop build (no webkit2gtk)
./scripts/install.sh --uninstall              # remove the installation (keeps data)
```

The desktop build requires the webkit2gtk/GTK development packages
(`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev`); use `--skip-desktop`
on machines without them. Re-running the script after pulling new sources
updates the installation in place, preserving the user data directory. The
install layout is `$PREFIX/bin/{nib,nib-desktop,nib-mcp}` with the runtime
under `$PREFIX/lib/nib/runtime`.

The installation provides:
- `$PREFIX/bin/nib-desktop` — Tauri desktop app (canonical interface).
- `$PREFIX/bin/nib` — Headless CLI binary and web server (`nib serve [--open]`).
- `$PREFIX/bin/nib-mcp` — JSON-RPC Stdio MCP server for LLMs.
- `$PREFIX/share/applications/nib.desktop` — Desktop entry and application menu icon.

---

## Architecture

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

---

## CLI Usage Guide

### 1. Library Statistics (`nib stats`)
```bash
nib stats
```
Displays total items, documents, chunks, chunked vs. pending/metadata-only count, document type breakdown, file format breakdown, and earliest/latest indexing timeline.

### 2. Directory Indexing (`nib index`)
```bash
# Index directory with chunking and enrichment
nib index ./papers/

# Index metadata only without fulltext chunking
nib index --metadata-only ./papers/

# Fast index skipping online enrichment
nib index --no-enrich ./papers/
```

### 3. Listing & Pagination (`nib list`)
```bash
# Display first page (default 50 items)
nib list

# View next page using keyset cursor
nib list --after 50 --limit 25

# Stream and display all items across all pages
nib list --all
```

### 4. Deterministic Search (`nib search`)
```bash
# Full text and metadata search
nib search "quantum computing"

# Search only items metadata
nib search "superconductivity" --scope items --limit 10
```

### 5. Bibliographic Import & Export (`nib import` / `nib export`)
```bash
# Import BibTeX, RIS, or CSL-JSON
nib import references.bib

# Export entire library to BibTeX
nib export --all --format bibtex > library.bib

# Export Zotero-compatible BibTeX with linked paths to existing files
nib export --all --format zotero-bibtex > library-zotero.bib

# Generate APA / MLA / Chicago citation
nib cite 42 --style apa
```

### 6. Live Refresh and Restorable Archives
When the GUI and CLI use the same data directory, committed CLI indexing changes
are detected automatically by the open GUI. The library and active search reload
without a manual refresh:

```bash
# The open GUI observes committed batches from this run
nib index ./papers/ --batch-size 25 --concurrency 8
```

Create and restore a versioned ZIP archive from the CLI:

```bash
# Create an archive at the requested path
nib backup create ./nib-backup.zip

# Validate and restore an archive into the current data directory
nib backup restore ./nib-backup.zip --yes
```

Archives contain a consistent SQLite snapshot, managed content-addressed
attachment blobs, and integrity metadata. Files stored outside Nib's managed
attachment directory are recorded as paths in the manifest and are not copied.
Restore validates the archive before replacing the current managed database and
blobs, and requires the Nib writer lock to be available.

### 7. Bibliographic MCP Access
Launch the local MCP server over stdio with `nib-mcp` (or `nib mcp`). The
server exposes bibliographic search and retrieval through `search`,
`list_papers`, and `get_paper`, plus `export_bibtex`,
`export_zotero_bibtex`, `export_ris`, and `export_csl_json`. MCP reads the same
local library as the CLI and desktop app; it does not add a network transport.

### 8. Directory Filtering with `.nib_ignore`
Place a `.nib_ignore` manifest at the root of any indexed directory to
exclude files, following gitignore-style syntax (`#` comments, `*`, `?`,
`**`, `!` negation, anchored `/` patterns):

```bash
# Example .nib_ignore
# skip scratch and drafts
scratch/
drafts/**
*.tmp
!final.tmp
```

Ignored files are skipped by `nib index` and browser `webkitdirectory`
folder uploads; the manifest itself is never ingested. Skipped counts are
reported in `IndexStats` and CLI output.

### 9. Provider Credentials via `.env`
Provider API keys and contact details load from a `.env` file in the Nib
data directory (falling back to alias keys like `OPENALEX_EMAIL`):

```bash
# data dir: $NIB_DATA_DIR/.env
NIB_OPENALEX_EMAIL=you@example.org
NIB_OPENALEX_API_KEY=...
NIB_SEMANTIC_SCHOLAR_API_KEY=...
NIB_PUBMED_API_KEY=...
NIB_GOOGLE_BOOKS_API_KEY=...
NIB_CROSSREF_PLUS_TOKEN=...
```

Precedence: process environment variables > `.env` file > defaults. See
`.env.example` for the full template. Credentials are never logged or
exposed via API endpoints.

### 10. Document Type Stencils (25 Work Types)
Nib owns 25 canonical work types (`article`, `book`, `book-chapter`,
`book-review`, `conference-abstract`, `conference-paper`, `data-paper`,
`dataset`, `dissertation`, `editorial`, `erratum`, `letter`, `libguides`,
`other`, `paratext`, `peer-review`, `preprint`, `reference-entry`,
`report`, `retraction`, `review`, `software`, `software-paper`,
`standard`, `supplementary-materials`). The `/schema` endpoint returns
structured field recipes per type, and BibTeX/RIS/CSL-JSON exports emit
`nib_type` markers for lossless round-trip re-imports. Legacy values
(`journal-article`, `thesis`, `webpage`, `patent`) are rejected by schema
validation but automatically normalized from external providers and codecs.

---

## Local Development

Prerequisites: Rust stable (1.80+), Node.js 20+ / 22+. Running
`cargo test --workspace` or building `nib-desktop` requires the Linux
webkit2gtk/GTK development packages (`libwebkit2gtk-4.1-dev libgtk-3-dev
librsvg2-dev`).

```bash
# Verify all tests across Rust crates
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
cargo run --release -p nib-cli -- serve --open

# Build the Tauri desktop app (release)
cargo build --release -p nib-desktop
```

The server shuts down automatically ~20 seconds after the browser tab is
closed (when launched with `--open`); running `nib serve` without `--open`
keeps the server alive until Ctrl+C. The desktop app talks to the Rust domain
service directly over Tauri IPC — no localhost server is involved — and shuts
the service down when the window closes.

---

## License & Attribution

AGPL-3.0-or-later. See [LICENSE](LICENSE) and [THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md).

Author: Emiliano M. Silva 🇧🇷
