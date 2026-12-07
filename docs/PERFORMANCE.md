# Large-library performance contract

Nib aims for interactive work proportional to the current working set, not
the total library. The release smoke and focused storage tests now exercise the
recovery/deployment paths; large-corpus benchmark numbers remain future work.

## Hard invariants

- Interactive browse paths use bounded SQL and keyset pagination.
- Search uses FTS5 plus a bounded candidate window and deterministic
  tie-breaking; it never ranks a downloaded corpus in the host or the browser.
- The authoritative library and derived index are separate. The index may be
  rebuilt without changing bibliographic data.
- Hash-based duplicate detection precedes ETL for a new file.
- No request fans out to every enrichment provider.
- Attachments remain filesystem blobs, not SQLite BLOBs.
- Background repair must never make an authoritative request wait for unrelated
  work.

## Ingest model

The intended successful path is:

    stream/hash -> duplicate lookup -> ETL -> optional enrichment
      -> authoritative commit -> derived index or durable repair

Blob staging occurs before the authoritative transaction so ETL can read a
stable content-addressed path. Every later failure either removes the new
unreferenced blob or queues conservative recovery. The derived index is
rebuildable and repair jobs are claimed only by the lock-owning process.

## Deployment limits

The host and ETL default to a 256 MiB request/response limit. Path-based
transfer avoids copying the upload through gRPC only inside the explicit
trusted shared-filesystem Compose deployment; remote ETL path access remains
disabled elsewhere.

## Benchmark expectations

Use synthetic 1k, 10k, and 100k bibliographic libraries and chunk-heavy
attachment fixtures. Record startup, resident memory, keyset page latency,
identifier lookup, representative item/full-text search, single-file ingest,
duplicate ingest, batch import throughput, job recovery time, and blob cleanup
time. Browser evidence must also record scroll long tasks, heap after many
pages, request counts on selection changes, and attachment memory.

An O(N) application scan, whole-corpus browser fallback, synchronous
all-provider enrichment, or unbounded worker creation is a defect regardless
of a local benchmark result.

## Frontend performance

The current production build emits approximately 0.64 kB HTML, 54.98 kB CSS,
and 242.34 kB JavaScript before gzip (Vite build on 2026-08-17). These are
bundle measurements, not live browser-performance evidence.

The UI starts with one bounded item page, uses fixed-height virtualization with
overscan, fetches later pages by cursor, limits search results, lazy-loads
inspector data, cancels superseded searches, and does not retain attachment
bytes in application state. These are source-level invariants, not a
substitute for a 100k-item browser benchmark.

Future browser benchmarks should record long tasks, heap after many pages,
selection/request churn, search cancellation, and attachment memory through
the production static-serving topology.
