# Toth documentation

This directory is the canonical source for human-facing Toth documentation.
Each topic has one owner; the root `README.md` and `AGENTS.md` are entrypoints
that link here, while `.agents/` contains only executable orchestration state
and agent-control instructions.

## Start here

- [MVP audit](MVP_AUDIT.md) — current release decision, evidence summary, and
  deliberate product limits.
- [Validation](VALIDATION.md) — commands, measured results, and environment
  limitations for the release gate.
- [Architecture](ARCHITECTURE.md) — Pure-Rust unified workspace, storage, adapters, and UI ownership boundaries.
- [Historical Go Parity & API Specs](LEGACY_GO_PARITY.md) — Full historical specification of the Go prototype and 1:1 parity mapping.
- [Contracts](CONTRACTS.md) — frozen APIs, compatibility rules, and the live OpenAPI snapshot policy.

## Current Status

As of 2026-08-17, the measured local deployable-MVP gate is green. The current
desktop Debian package is `0.1.1`, with native attachment opening, managed and
external storage modes, and confirmed `toth purge --yes` documented and
verified locally. Docker-specific execution, hosted CI, and live external
provider behavior remain environment-dependent.

## Working documentation

- [Development](DEVELOPMENT.md) — contributor workflow and implementation
  constraints.
- [Testing](TESTING.md) — focused checks and full release verification.
- [Performance](PERFORMANCE.md) — bounded-query, ETL, UI, and benchmark
  expectations.
- [Frontend](FRONTEND.md) — UI development and production delivery.
- [User guide](USER_GUIDE.md) — storage locations and modes, file opening,
  purge, Debian upgrades, keyboard shortcuts, and terminal help.
- [Metadata enrichment](METADATA_ENRICHMENT.md) — provider policy and apply
  semantics.
- [External file review](FILE_REVIEW.md) — safe filename proposals, duplicate
  decisions, trash manifests, and operation journaling.

## Compatibility artifacts

- [Backend OpenAPI snapshot](contracts/backend-openapi.snapshot.json) — the
  checked-in compatibility baseline used by frontend contract tests.

Agent task state, review evidence, and dispatch procedures live under
[`.agents/`](../.agents/); those files are control-plane inputs rather than
additional product-documentation sources.
