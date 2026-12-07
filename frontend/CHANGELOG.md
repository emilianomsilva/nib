# Changelog

## Unreleased — Nib

- Renamed the application to Nib (binaries `nib`/`nib-desktop`/`nib-mcp`,
  crates `nib-*`, env `NIB_*`, data dir `~/.local/share/nib`).
- New nib app icon (fountain-pen nib) across web UI, desktop bundle, and
  system icons.

## Unreleased — 2026-08-11 deployable MVP gate

- The Svelte migration, typed API boundary, keyset paging, metadata,
  attachment, enrichment, import/export, and organization workflows are in the
  codebase and build successfully.
- Compose now delivers an immutable nginx UI, private ETL, trusted read-only
  path transfer, multipart attachments, durable jobs, and restart persistence.
- The frontend's snapshot/mocked HTTP tests are retained as fast checks but
  are no longer described as proof of live backend or browser integration.
- Live resource/OpenAPI parity, browser workflow, and production Compose smoke
  now run as release evidence; Docker/hosted-CI execution remains external.

## 0.1.0

- Rebuilt the earlier prototype as the Nib UI.
- Preserved the parchment/ink research aesthetic while removing cloud assets
  and prototype-only assumptions.
- Added typed HTTP resource modules, keyset paging, virtualization, document
  workflows, metadata editing, enrichment review, and a Vite static build.
