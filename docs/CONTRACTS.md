# Nib contracts and compatibility

The frozen compatibility surface is the public ETL Rust types, `nib.etl.v1`,
canonical metadata schema v1, existing HTTP route paths, and existing MCP tool
names. The deprecated `nib.enrich.v1` protobuf remains unchanged and unused
by new code. Breaking changes require an additive compatibility plan,
migration/rollback notes, and contract tests.

Public behavior is also contractual: adapters return safe errors, ETL failures
fail the affected ingest, provider failures preserve valid metadata, imports
return record-level diagnostics, durable retries execute registered work, and
MCP/CLI machine-readable output stays protocol/data-only.

## Frontend API contract matrix

The checked-in `contracts/backend-openapi.snapshot.json` is a compatibility baseline. The
live Compose gate additionally compares all frontend resource calls with the
served OpenAPI and checks every router operation's success response, required
path parameters, and frozen `ErrorResponse` error schemas.

| Capability | UI code | Backend contract | Audit status |
|---|---|---|---|
| Health, schema, metrics, revision, blob maintenance | Implemented | GET /health, /schema, /metrics, /database/revision; POST /maintenance/blob-gc | Live Compose coverage |
| Keyset library and item metadata | Implemented | page, item, metadata routes | Live browse/update/conflict coverage |
| Search and reader chunks | Implemented | POST /search, chunk routes | Derived-index and browser coverage |
| Collections and tags | Assignment and library filters implemented | collection/tag relation routes plus GET /items/page query filters | Backend owns membership and filtering |
| Saved searches | Create/execute/delete implemented | saved-search routes | Update/rename unavailable |
| Ingest and attachments | Multipart UI implemented | POST /ingest, item attachment routes, local POST /attachments/{id}/open | Live multipart/restart coverage; native opening locally verified |
| Notes, annotations, citations | Implemented | respective routes | UI workflows connected |
| Enrichment preview/apply/history | Implemented | enrichment routes | Host credentials and atomic apply |
| Import/export/citation formatting and archives | Implemented | import/export/cite routes; GET /backup/export | Shared app parser and archive boundaries |
| Jobs and retry | Status/retry UI implemented | job routes | Durable handlers and polling |
| Deduplication | UI implemented | dedup routes | Transaction, trash-manifest, and recovery evidence present |
| Library reset | CLI implemented | `nib purge --yes` | Managed state/blob cleanup preserves external files and cache |

## Route ownership

Every fetch call must live in src/api. The browser never contacts an
enrichment provider, parses bibliographic files, calculates rank, opens SQLite,
or calls ETL directly.

All declared resource calls currently have UI callers, including attachment
detail/chunk reads, collection detail, note detail, search rebuild, and exact
job reads. The live resource check fails if a declared method loses its caller.

## Contract maintenance

On an additive backend change:

1. update the live router/OpenAPI parity test and backend response tests;
2. refresh `docs/contracts/backend-openapi.snapshot.json` from the served contract;
3. update resource types and UI behavior;
4. add a live or browser workflow assertion for a user-visible route.

Frozen route paths and MCP names may not be removed merely to simplify the UI.
