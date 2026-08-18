# MVP readiness audit

Audit date: 2026-08-17
Scope: source topology, Go/Rust/frontend verification, HTTP/MCP/CLI contracts,
storage modes, native attachment opening, purge behavior, desktop packaging,
container deployment, task state, documentation, and dependency health.

## Verdict

**Toth's deployable-MVP gate is green for the measured local environment.** The
release run covered the full Go/Rust/frontend checks, live adapter contracts,
real Chrome workflows, trusted multipart ETL transfer, durable job recovery,
blob recovery, VCS-less E2E, and production Compose persistence/cleanup.

The 2026-08-17 follow-up also verified managed versus external storage behavior,
native default-application opening, confirmed library purge behavior, and an
in-place Debian package upgrade from `0.1.0` to `0.1.1` while preserving the
user data directory.

The local run used rootless Podman. Podman prints a rootless network teardown
warning, but the smoke script verifies that no Toth containers, volumes, or
networks remain. Docker-specific behavior remains untested.

This document records the measured release decision and current product
limits; command results are in [VALIDATION.md](VALIDATION.md).

## Current Evidence Collected

| Check | Result | Measured evidence |
|---|---|---|
| Go tests, race, vet, gofmt | Pass | `go test ./...`, `go test -race ./...`, `go vet ./...`, and repository formatting all pass. |
| Rust ETL/proto tests | Pass | 125 ETL unit tests, 12 integration tests, corpus extraction, and protobuf targets pass offline/locked. |
| Rust formatting and Clippy | Pass | `cargo fmt --check` and warnings-denied Clippy pass. |
| Frontend | Pass | `npm run check`, the current Vitest suite, and Vite build pass. |
| Live frontend/API contract | Pass | Prior live evidence covers 62 calls across 13 resource modules and 66 router operations; the current snapshot additionally documents local `POST /attachments/{id}/open`. |
| Browser workflow | Pass | Chrome verifies health, browse/select, metadata conflict 409, search, ingest, attachment workflow, and job outcome. |
| Portable MVP E2E | Pass | VCS-less builds, ETL/API health, ingest/search/metrics, lock rejection, SIGTERM, CLI status/list/export. |
| Production Compose | Pass | Clean image build, multipart ingest, chunks, attachment upload/download, API restart persistence, and resource cleanup. |
| npm/go/Rust advisory scans | Pass with warnings | npm audit and govulncheck report none; cargo audit has no vulnerabilities and reports only unmaintained `fxhash`/`ttf-parser`. |
| Native attachment opening | Pass | The local-only open route resolves a tracked regular file and launches the platform default application; Files, Reader, row Enter, and row double-click are wired. |
| Confirmed purge | Pass | `toth purge --yes` clears authoritative records, parsed chunks, derived indexes, and managed blobs while preserving external originals, `.toth_trash`, and provider cache. |
| Debian desktop package | Pass | `Toth_0.1.1_amd64.deb` installs over `0.1.0`; a temporary `dpkg` upgrade preserved a sentinel in the user data directory. |

The Compose test was run against only Toth's temporary services and volume.
The cleanup script checks containers, volumes, and networks explicitly.
Rootless Podman still emits a network-process permission warning while removing
the network, but no Toth resources remain afterward.

## Remaining Product Limits and Resolved Controls

| Area | Current state |
|---|---|---|
| Blob lifecycle | Content-addressed staging, shared-reference deletion, dry-run/apply recovery, cancellation, and conservative hash/content checks are tested. |
| Storage modes | Managed imports are the recommended portable default; `--external` records path, SHA-256, size, mtime, and path version without copying or owning the original. |
| Native file access | The desktop/API open operation is local-only and delegates to the operating system default application; missing files cannot be opened, while external modifications remain visible to review workflows. |
| Library reset | The explicit `toth purge --yes` command removes managed library state and bytes but intentionally preserves external originals, `.toth_trash`, provider cache, and schema. |
| Desktop upgrades | Debian package `0.1.1` keeps the stable package name and data directory for in-place local upgrades. |
| Enrichment | Host credentials are explicit and redacted; OpenAlex-first targeted fallback and atomic selected apply are implemented. |
| Import | HTTP/CLI use the typed application content operation; BibTeX, RIS, and CSL-JSON codecs are bounded and tested. |
| Adapter contracts | Live checks cover 66 router operations, required path parameters, response/error schemas, strict MCP behavior, and all frontend resource callers; the current snapshot adds the native attachment-open route. |
| Deployment | Compose serves immutable nginx UI assets, keeps ETL private, transfers trusted paths read-only, and uses a coherent 256 MiB limit. |
| Jobs | Registered durable index/blob handlers, exact-ID retry, leases, stale recovery, and restart tests are present. |
| Rust dependencies | Vulnerable `lopdf` versions were unified to 0.42. Cargo audit has no vulnerabilities; `fxhash` and `ttf-parser` remain unmaintained transitive warnings. |
| Compatibility | Deprecated `toth.enrich.v1` remains unchanged and unused by new Go code. The ETL dump example is retained as a hardened developer diagnostic. |
| Product scope | No auth, embeddings, vector search, SSE/event stream, OCR, saved-search rename, or full CSL/Zotero style engine. |

## Integration map and unconnected paths

The normal browser route is:

    Svelte multipart upload
      -> POST /ingest or POST /items/{id}/attachments
      -> app IngestReader/AddAttachmentReader
      -> API-local content-addressed blob
      -> ETL Extract(path)

The final edge is now exercised by Compose: the API writes a content-addressed
blob, ETL reads the identical path from its read-only volume, and the API
persists metadata/chunks before the smoke verifies the result. All declared
frontend resource methods have UI callers; backend-only compatibility routes
remain served and are covered by the OpenAPI contract check.

## Verified Data Integrity Requirements

The current release evidence verifies these requirements:

1. A failed ingest or attachment upload leaves no partial authoritative rows,
   falsely completed job, or uncollectable blob.
2. A blob is removed only when it is provably unreferenced; shared
   content-addressed blobs are never deleted because one attachment is removed.
3. Every job status transition is owned by its exact job ID and every retry has
   a registered durable handler.
4. A derived-index failure is observable, queued, and eventually repaired, or
   is returned as an explicit failed operation — never silently lost.
5. Provider credentials, raw document bytes, complete chunks, and internal SQL
   or filesystem errors do not enter logs or public API errors.
6. Existing HTTP paths, MCP tool names, ETL protobuf fields, and canonical
   metadata v1 remain additive-compatible.

## Deployable-MVP acceptance definition

“Deployable” means more than a local development server:

- Compose (or an equivalently documented deployment) starts API, ETL, and a
  production-built UI without Vite dev mode.
- A browser can upload a supported document, see the created item, attach a
  second document, search extracted text, and retrieve an attachment after a
  service restart.
- The container test covers multipart ingest, attachment upload, persistence,
  API-to-ETL transfer policy, health checks, cleanup, and the process lock.
- Full Go/Rust/frontend checks are green, the live OpenAPI/route contract is
  verified, and a browser-level core workflow test is green.
- Dependency scans are recorded for Go, npm, and Rust; no unresolved critical
  or high advisory is accepted without an explicit risk decision.
- Documentation reports measured evidence and remaining product limits rather
  than aspirational implementation claims.

## Non-goals retained

This audit does not change the locked decisions: no authentication, embedding
or vector search, HTTP MCP, bundled LLM/chat, multi-user libraries, or a new
Rust application layer. The current built-in APA/MLA/Chicago formatter is not
a full CSL/Zotero style engine.

## UI readiness and intentional gaps

The typed browser workflow is release-integrated: library browsing, metadata
editing, search/chunks, import/export/citation, multipart ingest, attachments,
enrichment preview/apply/history, notes, annotations, citations, jobs, retry,
deduplication, and immutable nginx delivery are covered by the current checks.

The following remain explicit product gaps rather than hidden client-side
workarounds:

- collection and tag content browsing has no dedicated paginated route;
- saved-search rename/update is unavailable;
- there is no SSE/event source, so job status uses polling;
- ingest does not expose a browser-side enrich/no-enrich policy switch.

No gap may be filled with a whole-library download, browser parser/provider
request, synthetic metadata, fake job transition, or client-side ranking.

## Completed remediation

The release remediation tasks are complete and their executable state remains
in `.agents/tasks/` for reproducibility. This audit intentionally records the
current behavior and evidence rather than duplicating the task-by-task history.
