# Toth Agent Orchestration

This directory is the execution contract for completing Toth's backend. Read
the repository `AGENTS.md` first, then read [manifest.md](manifest.md),
[config.json](config.json), and the current state file before selecting work.
Human-facing architecture, contracts, testing, and release documentation is in
the canonical [`docs/`](../docs/README.md) tree. This directory contains only
the agent control plane: executable task metadata, state, reviews, validation,
and the concise procedures below.

Every dispatch must use the absolute-path contract emitted by
`bash .agents/dispatch-context.sh <task-id>` after `bash .agents/validate.sh`
passes. The context includes the repository root, task file, canonical task
docs, and declared outputs.

## Current status

Tasks `00`–`20` describe the completed foundation. Tasks `21`–`33` now have
measured local completion evidence for the application boundary, import,
enrichment, persistence, contracts, deployment, frontend, and release gate.
Follow-up work must preserve the documented Podman/Docker and hosted-CI
limitations rather than reopening completed evidence without a regression.

## Required agent workflow

1. Inspect `git status --short`; preserve existing user changes and never use
   destructive reset or checkout commands.
2. Read the root `AGENTS.md`, this directory's manifest, the selected task, and
   every dependency listed by that task.
3. If `.codegraph/` exists, use CodeGraph before searching source symbols.
4. Resolve the repository root with `git rev-parse --show-toplevel` and pass
   absolute paths for the worktree, task file, manifest, state file, task docs,
   and output files to every subagent.
5. State the task scope, frozen contracts, affected packages, and verification
   commands before editing.
6. Keep domain logic in `crates/app`, persistence and SQL in
   `crates/storage`, and HTTP/MCP/CLI (`crates/httpapi`, `crates/mcp`, `crates/cli`) as translation adapters.
7. Implement the smallest compatible change, add focused tests, and run the
   relevant checks. Never add authentication, embeddings, vector search, or bundled LLM behavior.
8. Review the diff for data loss, secret leakage, protocol drift, and ignored
   errors. Run `bash .agents/validate.sh` before changing task state.
9. Update the task status, progress state, and review evidence in the same
   change. A task is `done` only when its acceptance criteria and dependencies
   are evidenced.

## Safe editing and review procedure

Before editing, inspect the current worktree, read the selected task and its
dependencies, identify frozen contracts and data-loss/deployment impact, and
use CodeGraph before opening implementation source when `.codegraph/` exists.
Keep SQL and transactions in `crates/storage`, workflows in `crates/app`,
and adapters as translators. Do not add provider network calls to tests or
expose credentials, raw documents, chunks, or internal errors.

Before completion, run focused checks and the relevant full gate; adapter work
needs live contract evidence, UI work needs browser evidence, and deployment
work needs multipart-aware Compose evidence. Review the complete diff for data
loss, locks, secrets, protocol drift, and documentation drift. Record exact
commands, results, limitations, and the decision in a review file, then run
`bash .agents/validate.sh`.

## Task metadata rules

Each task JSON declares an ID, scope, dependencies, canonical docs, contracts,
outputs, acceptance criteria, status, and attempts. `state/progress.json` must
contain exactly one matching entry per task; `completed` contains only `done`
tasks, `failed` only `failed` tasks, and `current_batch` only dispatchable
statuses. Update task JSON, state, and review evidence together. Do not encode
an undecided product or security choice only in task metadata.

## State vocabulary

Task files use `pending`, `ready`, `running`, `review`, `debug`, `done`, or
`failed`. `state/progress.json` is the aggregate source used by dispatchers;
its task entries, `current_batch`, `completed`, and `failed` lists must agree
with the individual task files. A `done` task must be represented in
`reviews/completed-tasks.md` or a more specific review artifact.

## Backend completion gate

The backend is complete only when all of the following are true:

- BibTeX, RIS, and CSL-JSON imports work with per-record results and atomic
  persistence for each valid record.
- Enrichment calls the seven-provider Go pipeline, persists deterministic
  merges and provenance, and never exposes credentials in traces or logs.
- Ingest and deduplication are atomic; job transitions are ID-specific and
  concurrency-tested; storage owns SQL, FTS5, pagination, and locking.
- HTTP/OpenAPI, MCP, and CLI contracts are validated without breaking frozen
  route paths or tool names.
- Go tests, race tests, vet, formatting, locked/offline Rust tests, clippy,
  Rust formatting, E2E, and container smoke checks pass.
- Documentation and `.agents/` state describe the verified implementation,
  not an aspirational architecture.

Run `bash .agents/validate.sh` to check the orchestration metadata before
dispatching the next batch.
