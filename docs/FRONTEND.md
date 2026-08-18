# Toth UI

Toth UI is the Svelte 5 + TypeScript browser workstation for the Toth HTTP
API. The backend remains authoritative for library data, parsing, extraction,
ranking, enrichment, citations, jobs, and attachment storage.

## Current status

The UI type-checks, its 29 Vitest tests pass across 13 suites, and Vite emits a static build.
The production path is an immutable nginx image built by `Containerfile.ui`.
Compose serves it on loopback, proxies same-origin `/api`, and the live smoke
proves browser selection, metadata conflicts, search, ingest, attachments, and
job status against the real API.

## Development

Requirements: Node.js 20.19+ or 22.12+, plus a locally running Toth API and
ETL service.

    npm install
    npm run dev

Open http://127.0.0.1:4173. Vite proxies /api to the default API address
http://127.0.0.1:8095. Set TOTH_API_URL for a different development API.

    TOTH_API_URL=http://127.0.0.1:9000 npm run dev

## Checks

    npm run check
    npm test
    npm run build

These validate typed UI behavior and the static bundle. The production gate
also runs `node ../scripts/frontend-live-contract.mjs`,
`node ../scripts/http-openapi-contract.mjs`,
`node ../scripts/browser-smoke.mjs`, and the multipart-aware Compose smoke.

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

## Delivery

Node is a build-time dependency only. The production path serves immutable
`dist` assets through nginx with health checks and no Vite runtime. `TOTH_UI_PORT`
controls the loopback port; local development remains the Vite workflow above.
