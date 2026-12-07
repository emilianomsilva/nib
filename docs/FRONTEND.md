# Nib UI

Nib UI is the Svelte 5 + TypeScript browser workstation for the Nib HTTP
API. The backend remains authoritative for library data, parsing, extraction,
ranking, enrichment, citations, jobs, and attachment storage.

## Current status

The UI type-checks, its 39 Vitest tests pass across 16 suites, and Vite emits a static build.
The production path is an immutable nginx image built by `Containerfile.ui`.
Compose serves it on loopback, proxies same-origin `/api`, and the live smoke
proves browser selection, metadata conflicts, search, ingest, attachments, and
job status against the real API.

## Development

Requirements: Node.js 20.19+ or 22.12+, plus a locally running Nib API and
ETL service.

    npm install
    npm run dev

Open http://127.0.0.1:4173. Vite proxies /api to the default API address
http://127.0.0.1:8095. Set NIB_API_URL for a different development API.

    NIB_API_URL=http://127.0.0.1:9000 npm run dev

## Checks

    npm run check
    npm test
    npm run build

These validate typed UI behavior and the static bundle. The production gate
also runs `node ../scripts/frontend-live-contract.mjs` against a live server.

## Architecture

- src/api is the only fetch boundary and owns typed resource modules.
- src/state owns workspace, library, search, and selection state.
- src/shell provides the persistent research workspace.
- src/features contains library, metadata, search, reader, organization,
  attachments, notes, citations, and enrichment interactions.
- src/design contains the parchment/ink design tokens and responsive layout.

The UI uses bounded keyset pages, fixed-height virtualization, lazy inspector
loading, cancellable searches, and server-owned ranking. It must not add a
whole-library browser fallback, direct provider request, local parser, or
client-side ranking implementation.

## External Changes and Archives

- `src/state/databaseRevision.svelte.ts` polls the backend revision signal and
  refreshes library/search state when another Nib process commits changes.
  This is used by both the browser API and the Tauri IPC bridge.
- The **Export references** dialog provides **Full archive** alongside normal
  BibTeX, RIS, and CSL-JSON exports. The UI downloads the versioned archive;
  restoration is intentionally performed through the CLI.

## Delivery

Node is a build-time dependency only. The production path serves immutable
`dist` assets through nginx with health checks and no Vite runtime. `NIB_UI_PORT`
controls the loopback port; local development remains the Vite workflow above.
