# User Guide

Nib is a fast, local-first academic reference manager.

## Storage Locations

Nib stores its library data under:

```
~/.local/share/nib/
```

| File / Folder | Purpose |
|---|---|
| `nib.db` | Authoritative SQLite database (items, canonical metadata, attachments, tags, collections, notes, citations, jobs). |
| `attachments/blobs/` | Content-addressed original document store indexed by SHA-256. |
| `cache/` | 30-day response cache for academic metadata providers. |
| `nib.lock` | Cross-platform writer process lock. |

Development runs default to `./data/`. Set `NIB_DATA_DIR` or `NIB_DB` to customize the data location.

---

## Desktop & Web Interface

### Viewing & Navigating References
- **Infinite Scrolling**: The library table and card views automatically load subsequent items as you scroll down.
- **Total Count Indicator**: The library toolbar informs the total count of items in the library and active filters.
- **Open Document in Default Reader**:
  - Press `Enter` on any selected reference in the library list or card grid.
  - Or **Double-Click** the reference.
  - Nib launches the document using your operating system's default viewer (`xdg-open` on Linux, `open` on macOS, `rundll32` on Windows).
- **Embedded Reader View**: Click "Open in reader" to browse extracted section chunks and highlight citations inside Nib.

### Fast FTS5 Search
- Press `F1` or `/` to focus the search bar.
- Type any query: titles, authors, keywords, fulltext phrases, DOIs, or PMIDs.
- Results return instantly with BM25 relevance scoring and highlighted snippets.
- Use the **Search Options** menu to filter by document type, collection, tag, year range, or starred status.

### Exporting References
- Click **Export** in the top toolbar or press the Export button.
- Choose your **Export Scope**:
  - **Entire library** (exports all references)
  - **Selected references** (when items are checked)
  - **Current search results** (exports only matched search hits)
  - **Current reference**
- Choose your **Format**: BibTeX (`.bib`), RIS (`.ris`), or CSL-JSON (`.json`).
- For a complete restorable archive, choose **Full archive** in the footer of
  the **Export references** dialog. This includes the SQLite library and
  managed attachment blobs, but external attachment paths are recorded in the
  manifest without copying the external files.

### Importing Files & Folders
- Click **Import** in the header.
- Drop any files or an entire folder:
  - Supports PDF, EPUB, DOCX, Markdown, Text, HTML, BibTeX, RIS, and CSL-JSON.
- **Chunking Behavior**: Full extraction and chunking runs by default. If fulltext extraction encounters an issue, metadata is preserved with `chunk_status = 'failed'`.

### Live Refresh During CLI Indexing
The desktop and browser interfaces watch the database revision while open. If a
separate CLI process indexes the same data directory, committed batches appear
automatically in the library and active search without a manual reload:

```bash
nib index ./papers/ --batch-size 25 --concurrency 8
```

The UI observes committed state; the CLI remains the source of progress and
error details for the indexing run.

---

## CLI Reference

### Statistics
```bash
nib stats
```
Displays comprehensive metrics: total items, documents, fulltext chunks, chunked vs metadata-only status, document types, file formats, and indexing date range.

### Ingestion & Directory Indexing
```bash
# Index with fulltext chunking and online enrichment
nib index ./papers/

# Index metadata only (fast cataloging without chunking)
nib index --metadata-only ./papers/

# Index without online enrichment
nib index --no-enrich ./papers/
```

### Keyset & Streaming Listing
```bash
# List first 50 items
nib list

# Paginate after specific ID
nib list --after 50 --limit 25

# Stream and display all items across all pages
nib list --all
```

### Deterministic Search
```bash
# Search items and chunks
nib search "catalysis kinetics"

# Scope search to items metadata only
nib search "graphene oxide" --scope items --limit 10
```

### Import & Export
```bash
# Import BibTeX
nib import ./refs.bib

# Export entire library to BibTeX
nib export --all --format bibtex > my_library.bib

# Export Zotero BibTeX without copying Nib's external files
nib export --all --format zotero-bibtex > my_library-zotero.bib
# In Zotero, enable linked files when importing this BibTeX file.

# Generate APA / MLA / Chicago citation
nib cite 10 --style apa
```

### Restorable Archives
```bash
# Create a versioned ZIP archive of the database and managed blobs
nib backup create ./nib-backup.zip

# Validate and restore into the current Nib data directory
nib backup restore ./nib-backup.zip --yes
```

Restore validates the manifest, checksums, database schema, and SQLite
integrity before replacing the current managed state. Close other Nib writer
processes first so the restore can acquire `nib.lock`. External attachment
files are not copied into the archive; their paths remain manifest-only.

### Bibliographic MCP Access
Configure an MCP client to launch `nib-mcp` over stdio, or run `nib mcp`.
The bibliographic tools include:

- `search` for deterministic FTS5 search.
- `list_papers` for paginated library listings.
- `get_paper` for a reference and its available document details.
- `export_bibtex`, `export_zotero_bibtex`, `export_ris`, and `export_csl_json`.

MCP uses the same local data directory as the CLI and desktop app and does not
expose an HTTP or network transport.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `F1` | Focus global search bar. |
| `F2` | Open "Add reference" dialog. |
| `F3` | Save the active metadata editor. |
| `F4` | Toggle sidebar visibility. |
| `F5` | Toggle metadata inspector panel. |
| `F6` | Open the safe FTS command console. |
| `F7` | Open shortcut help. |
| `Enter` | Open the reference in the system default application. |
| `Double-click` | Open the reference in the system default application. |
| `Space` | Select or toggle the current row. |
| `Arrow Up / Down` | Navigate rows up or down. |
| `Delete` | Delete the selected reference (prompts confirmation). |
| `Escape` | Close any active modal, dialog, or reader view. |
