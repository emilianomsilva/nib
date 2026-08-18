# Completed task review index

All tasks below are complete. Detailed release evidence is recorded in
[`2026-08-11-mvp-release-gate.md`](2026-08-11-mvp-release-gate.md), with the
current public decision and command results in [`docs/MVP_AUDIT.md`](../../docs/MVP_AUDIT.md)
and [`docs/VALIDATION.md`](../../docs/VALIDATION.md). This index is kept
machine-checkable so `.agents/validate.sh` can verify task/state/review
consistency; it is not a second implementation history.

## 00-schema-contract
- Decision: done; canonical metadata schema v1 and fixtures are maintained.

## 01-rust-etl-boundary
- Decision: done; the ETL/protobuf boundary remains frozen and tested.

## 02-go-bootstrap
- Decision: done; the Go host and shared service boundary are established.

## 03-go-storage-migration
- Decision: done; SQLite migrations, repository primitives, locking, attachments, and jobs are covered.

## 04-go-enrichment
- Decision: done; provider clients, cache, normalization, and merge helpers are covered.

## 05-go-app-pipeline
- Decision: done; application use cases and ingest pipeline are covered.

## 06-go-fts5
- Decision: done; deterministic FTS5 indexing and search are covered.

## 07-go-export
- Decision: done; bibliographic exporters and citation formatters are covered.

## 08-go-http-api
- Decision: done; HTTP routes and adapter behavior are covered.

## 09-go-mcp
- Decision: done; MCP stdio protocol and tool behavior are covered.

## 10-go-cli
- Decision: done; CLI commands and flag behavior are covered.

## 11-deployment-observability
- Decision: done; deployment, health, process safety, and E2E harness foundations are covered.

## 12-migration-parity-cleanup
- Decision: done; obsolete Rust host scope was removed while deprecated compatibility proto was retained.

## 13-etl-extraction-quality
- Decision: done; extraction-quality regressions and corpus fixtures are covered.

## 14-export-csl-id
- Decision: done; stable CSL-JSON identifiers are covered.

## 15-cli-flag-ordering
- Decision: done; position-independent flags and unknown-flag errors are covered.

## 16-ingest-response-docs
- Decision: done; ingest counts and search pagination are documented and tested.

## 17-put-partial-update-regression
- Decision: done; partial item update behavior has regression coverage.

## 18-etl-title-latin1-anomalies
- Decision: done; title, author, and XMP extraction anomalies are covered.

## 19-mcp-notification-id
- Decision: done; notification-with-id behavior remains protocol-compatible.

## 20-app-boundary
- Decision: done; domain operations are routed through the application service.

## 21-production-import
- Decision: done; bounded codecs, diagnostics, and the application import boundary pass.

## 22-enrichment-integration
- Decision: done; host configuration, targeted fallback, redaction, and atomic apply pass.

## 23-atomic-persistence-jobs
- Decision: done; authoritative rollback and exact job transitions pass.

## 24-storage-search-locking
- Decision: done; bounded search, derived-index behavior, and process locking pass.

## 25-adapter-contracts
- Decision: done; HTTP/OpenAPI, MCP, CLI, and frontend surface checks pass.

## 26-backend-quality-gate
- Decision: done; portable Go/Rust checks, E2E, shutdown, and lock assertions pass.

## 27-documentation-sync
- Decision: done; current docs are consolidated under `docs/` and metadata is synchronized.

## 28-trusted-etl-transfer
- Decision: done; private read-only transfer, 256 MiB limits, multipart ingest, and cleanup pass.

## 29-durable-job-execution
- Decision: done; registered handlers, exact retries, leases, stale recovery, and restart tests pass.

## 30-blob-lifecycle-recovery
- Decision: done; staged failure recovery, shared references, dry-run/apply, and safety checks pass.

## 31-frontend-live-contract
- Decision: done; 62 live resource calls, 66 API operations, and Chrome workflow pass.

## 32-production-frontend-delivery
- Decision: done; immutable nginx delivery, same-origin proxying, health checks, and Compose smoke pass.

## 33-full-mvp-release-gate
- Decision: done locally; the full release suite and dependency scans pass with documented Podman/Docker/CI limitations.
