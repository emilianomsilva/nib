# Toth Testing and Verification

Run focused checks first, then the full workspace release gate. The authoritative command list and measured results are in [VALIDATION.md](VALIDATION.md).

## Focused Rust Workspace Checks

```bash
export CARGO_BUILD_JOBS=3

# Run all workspace crate tests (toth-etl, toth-storage, toth-app, toth-httpapi, toth-mcp, toth-enrich, toth-codec)
cargo test --workspace

# Lint all workspace crates with zero warnings
cargo clippy --all-targets --all-features -- -D warnings

# Check workspace code formatting
cargo fmt --all -- --check
```

## Frontend Checks

Run from `frontend/`:

```bash
cd frontend
npm run check
npm test
npm run build
```

The frontend test suite covers:
- Typed request and response serialization with the OpenAPI 3.0 contract.
- Virtualized keyset list scrolling and library pagination.
- Independent light/dark theme persistence and context-aware palette switching.
- Keyboard navigation (selection, Enter/double-click OS reader opening, shortcuts).
- Batch tagging, collections, star/unstar, and reference deletion.
- In-memory mock API integration verifying all REST endpoints.

## E2E Shell Verification

Run the end-to-end integration script against the compiled binary:

```bash
./scripts/rust-e2e.sh
```

This verifies:
- Health and diagnostics endpoints.
- Single and multipart file ingestion with atomic extraction.
- Deterministic FTS5 BM25 search queries.
- Keyset cursor pagination.
- Streaming byte-range attachment download and OS application launching.
- 2-phase metadata enrichment preview and apply cascade across 7 providers.
- Durable background job leases, heartbeat updates, and stale job recovery.
- BibTeX / RIS / CSL-JSON import and export.
- Cross-platform process locking safety.

## External Provider Mocking

External provider calls (OpenAlex, CrossRef, PubMed, Semantic Scholar, DBLP, Google Books, Open Library) are mocked in unit tests to guarantee deterministic offline testing. Live enrichment utilizes an SHA-256 keyed on-disk cache with a 30-day TTL.
