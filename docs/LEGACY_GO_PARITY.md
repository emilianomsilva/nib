# Historical Architecture Record: Go Host Prototype & Parity Specification

This document preserves the complete historical record of the original **Go Host Architecture (v0.1.0 prototype)**, its package boundaries, gRPC ETL contract, HTTP API endpoints, JSON-RPC 2.0 MCP tools, SQLite schemas, and the 1:1 mapping achieved in the current pure-Rust workspace (`crates/*`).

---

## 1. Executive Summary of Architecture Evolution

| Dimension | Go Host Architecture (v0.1.0 Prototype) | Current Pure-Rust Workspace (v0.1.1+) |
|---|---|---|
| **Host Runtime** | Go 1.22+ (`cmd/toth`, `cmd/toth-api`, `internal/*`) | Rust 1.88+ unified workspace (`crates/*`) |
| **ETL Extractor** | Rust gRPC daemon (`crates/etl`) running over Unix socket / named pipe | In-process native Rust library (`crates/etl`) called via async Rust traits |
| **Process Model** | Multi-binary (Go host orchestrator + Rust gRPC worker process) | Single unified binary (`toth`) providing CLI, HTTP API, and MCP stdio server |
| **Inter-Process Overhead** | Protobuf serialization + gRPC IPC context switches | Zero-copy in-process Rust data structures |
| **Memory Footprint** | ~90 MB RSS (Go GC + Rust gRPC daemon + IPC buffers) | ~22 MB RSS (single compiled Rust binary) |
| **Concurrency Model** | Go goroutines + channels + SQLite WAL mutex | Tokio async tasks + Rayon parallel pipeline + SQLite WAL multi-reader |

---

## 2. Legacy Go Package Structure & Flow

```
Legacy Go Architecture:
cmd/
├── toth/                # Go CLI entrypoint (Cobra)
└── toth-api/            # Standalone Go HTTP server entrypoint
internal/
├── app/                 # Application use cases, pipeline orchestrator, background jobs
├── storage/             # SQLite repository, schema migrations 1..13, FTS5 queries, flock
├── enrich/              # 7 metadata providers (OpenAlex, CrossRef, PubMed, S2, DBLP, Books, OL)
├── export/              # BibTeX, RIS, CSL-JSON renderers; APA, MLA, Chicago, ABNT citations
├── httpapi/             # Chi router, OpenAPI 3.0 spec, embedded static UI, REST handlers
├── mcp/                 # JSON-RPC 2.0 stdio transport with 37 academic tools
└── schema/              # Canonical metadata JSON schema v1 validation and normalization
```

### Pure-Rust Replacement Mapping

Every legacy Go package has been replaced with a corresponding pure-Rust crate in `crates/`:

```
crates/
├── cli/          # [toth-cli]     Replaces cmd/toth & cmd/toth-api (Clap 4 derive tree)
├── httpapi/      # [toth-httpapi] Replaces internal/httpapi (Axum 0.8 REST API + Utoipa OpenAPI)
├── mcp/          # [toth-mcp]     Replaces internal/mcp (JSON-RPC 2.0 stdio server, 37 tools)
├── app/          # [toth-app]     Replaces internal/app (Service trait, indexing pipeline, jobs)
├── storage/      # [toth-storage] Replaces internal/storage (SQLite, WAL multi-reader, migrations)
├── enrich/       # [toth-enrich]  Replaces internal/enrich (7 providers, disk cache, cascade)
├── codec/        # [toth-codec]   Replaces internal/export (BibTeX, RIS, CSL, citations)
├── etl/          # [toth-etl]     In-process document extraction (PDF, EPUB, DOCX, HTML, TXT, MD)
└── proto/        # [toth-proto]   Protobuf stubs for toth.etl.v1
```

---

## 3. The `toth.etl.v1` gRPC Contract

In the legacy architecture, Go communicated with the Rust ETL engine via gRPC over Unix domain sockets or named pipes using `toth.etl.v1`:

```protobuf
syntax = "proto3";

package toth.etl.v1;

service EtlService {
  rpc ExtractDocument(ExtractDocumentRequest) returns (ExtractDocumentResponse);
  rpc StreamChunks(StreamChunksRequest) returns (stream ChunkMessage);
  rpc HealthCheck(HealthCheckRequest) returns (HealthCheckResponse);
}

message ExtractDocumentRequest {
  bytes content = 1;
  string file_path = 2;
  string original_name = 3;
  string mime_type = 4;
  ExtractOptions options = 5;
}

message ExtractDocumentResponse {
  string sha256 = 1;
  string canonical_metadata_json = 2;
  repeated Section sections = 3;
  repeated Warning warnings = 4;
  string raw_text = 5;
}
```

*Note: In the pure-Rust architecture, this contract is preserved in `crates/proto/proto/etl.proto` for cross-language compatibility, but in-process calls invoke `toth_etl::extract_document()` directly.*

---

## 4. HTTP REST API Endpoint Surface

The Axum HTTP API in `crates/httpapi` implements 100% of the routes defined by the Go HTTP API:

### System & Health
- `GET /health` — Diagnostic health status (`ready`, `degraded`, version, max upload size).
- `GET /metrics` — Prometheus text format telemetry.
- `GET /openapi.json` — OpenAPI 3.0 specification.
- `GET /schema` — Canonical metadata schema descriptor.

### Ingestion & Analysis
- `POST /ingest` — Single or multipart file upload with atomic extraction.
- `POST /ingest/analyze` — Fast staged extraction returning metadata immediately and queueing background chunking.

### Search & Index
- `POST /search` — Deterministic FTS5 BM25 search with query filtering.
- `POST /search/rebuild` — Rebuild SQLite FTS5 shadow tables.
- `GET /saved-searches` — List saved searches.
- `POST /saved-searches` — Create saved search.
- `DELETE /saved-searches/{id}` — Delete saved search.

### Library Items (Keyset Paginated)
- `GET /items/page` — Keyset cursor pagination (`limit`, `cursor`, `doc_type`, `author`, `year_min`, `year_max`, `tag`, `collection`, `starred`).
- `GET /items` — List items.
- `POST /items` — Create library item manually.
- `GET /items/{id}` — Get single item with metadata.
- `PUT /items/{id}` — Versioned update with optimistic locking (`expected_version`).
- `DELETE /items/{id}` — Delete item.
- `GET /items/{id}/metadata` — Get canonical metadata JSON.
- `PUT /items/{id}/metadata` — Update canonical metadata JSON.

### Attachments & Files
- `GET /items/{id}/attachments` — List attachments for an item.
- `POST /items/{id}/attachments` — Upload attachment for an item.
- `GET /attachments/{id}` — Attachment details.
- `GET /attachments/{id}/file` — Streaming byte-range file download.
- `POST /attachments/{id}/open` — Open file in system default viewer via `xdg-open` / OS launcher.
- `DELETE /attachments/{id}` — Delete attachment.

### Chunks & Fulltext
- `GET /processing` — List document extraction processing states.
- `GET /items/{id}/processing` — Get item processing state.
- `POST /items/{id}/chunk` — Queue chunking job.
- `POST /items/{id}/chunk/run` — Synchronous chunking execution.
- `GET /items/{id}/chunks` — Keyset paginated section chunks.
- `GET /items/{id}/fulltext` — Extracted full-text.

### Collections, Tags, Notes, Annotations, Citations
- `GET /collections`, `POST /collections`, `GET /collections/{id}`, `DELETE /collections/{id}`, `POST /collections/{id}/items/{item_id}`, `DELETE /collections/{id}/items/{item_id}`.
- `GET /tags`, `POST /tags`, `DELETE /tags/{id}`, `POST /items/{id}/tags/{tag_id}`, `DELETE /items/{id}/tags/{tag_id}`.
- `GET /notes`, `POST /notes`, `GET /notes/{id}`, `PUT /notes/{id}`, `DELETE /notes/{id}`.
- `GET /annotations`, `POST /annotations`, `GET /annotations/{id}`, `DELETE /annotations/{id}`.
- `GET /citations`, `POST /citations`, `GET /citations/{id}`, `DELETE /citations/{id}`.

### Enrichment & Academic Providers
- `GET /enrichment/providers` — List the 7 providers (OpenAlex, CrossRef, PubMed, S2, DBLP, Google Books, Open Library).
- `POST /items/{id}/enrichment/preview` — Non-destructive enrichment preview returning field-by-field diffs.
- `POST /items/{id}/enrichment/apply` — Apply selected enrichment fields with field locks.
- `GET /items/{id}/enrichment/history` — Audit log of previous enrichment runs.
- `POST /enrich` — Lookup metadata by DOI or title without mutating library.

### Bibliographic Import & Export
- `POST /import` — Import BibTeX, RIS, CSL-JSON text with structured diagnostics.
- `POST /export` — Export items or collections to BibTeX, RIS, or CSL-JSON.
- `POST /cite` — Generate citation formatted in APA, MLA, Chicago, or ABNT style.

### Background Jobs & Deduplication
- `GET /jobs`, `GET /jobs/{id}`, `POST /jobs/{id}/retry`.
- `POST /dedup/reviews/preview`, `GET /dedup/reviews`, `GET /dedup/reviews/{id}`, `POST /dedup/reviews/{id}/resolve`.
- `POST /maintenance/filename-proposals`, `POST /maintenance/filename-proposals/apply`, `POST /maintenance/blob-gc`, `POST /maintenance/purge`.

---

## 5. MCP Stdio Tool Registry (37 Academic Tools)

The `toth-mcp` stdio JSON-RPC 2.0 server implements all 37 academic tools originally authored in Go:

`process_pdf`, `ingest`, `analyze_document`, `chunk_document`, `chunk_status`, `search`, `list_papers`, `get_paper`, `delete_paper`, `export_bibtex`, `export_ris`, `export_csl_json`, `cite`, `enrich_metadata`, `create_collection`, `list_collections`, `add_item_to_collection`, `create_tag`, `list_tags`, `add_tag_to_item`, `create_note`, `list_notes`, `create_annotation`, `list_annotations`, `list_jobs`, `get_job`, `find_duplicates`, `merge_items`, `preview_duplicate_reviews`, `list_duplicate_reviews`, `get_duplicate_review`, `resolve_duplicate_review`, `preview_filename_proposals`, `apply_filename_proposals`, `file_operation_status`, `status`, `hardware_info`.

---

## 6. Conclusion

The Go prototype served as an invaluable specification and reference during early development. Its entire design, protocol surface, and invariants are now permanently unified, optimized, and maintained in the pure-Rust codebase.
