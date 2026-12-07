# External File Review

Nib has two storage modes for imported documents:

- Managed imports copy bytes into the content-addressed attachment store.
- External imports retain the user's absolute source path and record its
  SHA-256, byte size, mtime, and path version.

Only external originals are eligible for filename proposals. Managed blobs are
immutable and are never renamed by the review workflow.

Managed copy is the default across all adapters (CLI index/analyze without
`--external`, Tauri bridge ingest, MCP `ingest`/`analyze_document` with
`external` unset or false).

## Filename Workflow

1. `nib rename preview` or `POST /maintenance/filename-proposals` reads the
   persisted canonical metadata and produces a proposal beside the current
   file.
2. The default shape is `FirstAuthor et al. - Year - Title.ext`. Missing author
   or year fields are omitted; a persisted title is the fallback when canonical
   metadata is unavailable.
3. Names are sanitized, preserve the original extension, and are capped at 240
   UTF-8 bytes. Existing destinations and duplicate proposal destinations are
   conflicts, not suffix-renaming opportunities.
4. `rename apply` or the HTTP apply route requires explicit confirmation. Every
   source is rechecked as a regular non-symlink file and its hash, size, mtime,
   and path version are compared with the proposal before moving it.

Filesystem changes are recorded in `file_operation_journal`. Moves use a
no-clobber operation and are rolled back when a batch move fails. A journal
entry is marked `recovery_required` if the database phase cannot be completed.

## Duplicate Workflow

`dedup review` creates durable pair records from the existing deterministic
duplicate detector. Each review contains both library records, item versions,
match reason, and any tracked external files. The browser and MCP expose the
same comparison data.

Resolve a review as `keep_left`, `keep_right`, or `keep_both`. The first two
choices require confirmation, recheck both item versions, and move loser
external files to:

    <data-dir>/.nib_trash/files/

The append-only manifest at `.nib_trash/manifest.jsonl` records the original
path, trash path, item, hash, size, operation, and decision. No permanent file
deletion is performed by duplicate resolution. Managed blobs remain subject to
the normal validated blob recovery process.

## Adapter Contracts

- CLI: `rename preview`, `rename apply`, `dedup review`, `dedup show`, and
  `dedup resolve`.
- HTTP: `/maintenance/filename-proposals`,
  `/maintenance/filename-proposals/apply`, `/dedup/reviews`, and
  `/maintenance/file-operations/{operation_id}`.
- MCP: filename preview/apply, duplicate preview/list/show/resolve, and file
  operation status tools.
- GUI: Settings > Maintenance provides filename proposals and duplicate
  comparison with explicit keep buttons.

All adapters call the application service (`nib-app`). They do not open SQLite or move
files directly.
