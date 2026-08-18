# User Guide

Toth is a fast, local-first academic reference manager.

## Storage Locations

Toth stores its library data under:

```
~/.local/share/toth/
```

| File / Folder | Purpose |
|---|---|
| `toth.db` | Authoritative SQLite database (items, canonical metadata, attachments, tags, collections, notes, citations, jobs). |
| `attachments/blobs/` | Content-addressed original document store indexed by SHA-256. |
| `cache/` | 30-day response cache for academic metadata providers. |
| `toth.lock` | Cross-platform writer process lock. |

Development runs default to `./data/`. Set `TOTH_DATA_DIR` or `TOTH_DB` to customize the data location.

---

## Desktop & Web Interface

### Viewing & Navigating References
- **Infinite Scrolling**: The library table and card views automatically load subsequent items as you scroll down.
- **Total Count Indicator**: The library toolbar informs the total count of items in the library and active filters.
- **Open Document in Default Reader**:
  - Press `Enter` on any selected reference in the library list or card grid.
  - Or **Double-Click** the reference.
  - Toth launches the document using your operating system's default viewer (`xdg-open` on Linux, `open` on macOS, `rundll32` on Windows).
- **Embedded Reader View**: Click "Open in reader" to browse extracted section chunks and highlight citations inside Toth.

### Fast FTS5 Search
- Press `Ctrl + K` or `/` to focus the search bar.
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

### Importing Files & Folders
- Click **Import** in the header.
- Drop any files or an entire folder:
  - Supports PDF, EPUB, DOCX, Markdown, Text, HTML, BibTeX, RIS, and CSL-JSON.
- **Chunking Behavior**: Full extraction and chunking runs by default. If fulltext extraction encounters an issue, metadata is preserved with `chunk_status = 'failed'`.

---

## CLI Reference

### Statistics
```bash
toth stats
```
Displays comprehensive metrics: total items, documents, fulltext chunks, chunked vs metadata-only status, document types, file formats, and indexing date range.

### Ingestion & Directory Indexing
```bash
# Index with fulltext chunking and online enrichment
toth index ./papers/

# Index metadata only (fast cataloging without chunking)
toth index --metadata-only ./papers/

# Index without online enrichment
toth index --no-enrich ./papers/
```

### Keyset & Streaming Listing
```bash
# List first 50 items
toth list

# Paginate after specific ID
toth list --after 50 --limit 25

# Stream and display all items across all pages
toth list --all
```

### Deterministic Search
```bash
# Search items and chunks
toth search "catalysis kinetics"

# Scope search to items metadata only
toth search "graphene oxide" --scope items --limit 10
```

### Import & Export
```bash
# Import BibTeX
toth import ./refs.bib

# Export entire library to BibTeX
toth export --all --format bibtex > my_library.bib

# Generate APA / MLA / Chicago citation
toth cite 10 --style apa
```

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl/Cmd + K` | Focus global search bar. |
| `Ctrl/Cmd + N` | Open "Add reference" dialog. |
| `Enter` | Open the reference in the system default application. |
| `Double-click` | Open the reference in the system default application. |
| `Space` | Select or toggle the current row. |
| `Arrow Up / Down` | Navigate rows up or down. |
| `Delete` | Delete the selected reference (prompts confirmation). |
| `Ctrl/Cmd + [` | Toggle sidebar visibility. |
| `Ctrl/Cmd + ]` | Toggle metadata inspector panel. |
| `Escape` | Close any active modal, dialog, or reader view. |
