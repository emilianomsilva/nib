# nib-etl

Deterministic document extraction for Nib. The library reads TXT, Markdown,
HTML, PDF, EPUB, DOCX, DOC, and TeX/LaTeX files and returns versioned metadata,
sections, chunks, hashes, and structured warnings. It does not write library
state or call enrichment providers.

The command-line interface is available as nib-etl <path>. DOC support uses
antiword; a missing helper is a deployment failure and Word 97 fidelity is
limited.

## Transport safety

The frozen nib.etl.v1 gRPC boundary accepts either a path or inline content,
never both. The service binds to loopback by default. The container listens on
its private interface and has remote path access disabled by default.

Inline request and response messages are capped at 256 MiB. The library API can
handle larger local inputs, but a deployed gRPC caller must not advertise an
HTTP upload limit above the compatible ETL contract.

Enable NIB_ETL_ALLOW_REMOTE_PATH_ACCESS=true only for an explicitly trusted
caller with a mounted, read-only document/blob volume and no untrusted ETL
network exposure. The production Compose file applies this policy: ETL is on a
private network, has no published host port, and mounts the shared `/data`
volume read-only. Other deployments keep remote path access disabled and must
use inline content within the 256 MiB gRPC contract.

Extraction is CPU-bound. The gRPC service admits one extraction at a time by
default so concurrent requests do not oversubscribe the worker or parser
threads. Set `NIB_ETL_MAX_CONCURRENT` to a positive value after benchmarking
the target machine; start conservatively at one or two. If the PDF parser's
Rayon pool is enabled, benchmark `RAYON_NUM_THREADS` alongside that setting
rather than multiplying both limits blindly.

The host application stages uploads as content-addressed blobs, persists authoritative
metadata/chunks, and queues conservative blob recovery work when a later step
fails. `nib blob-gc` supports dry-run and applied cleanup under the writer
lock; uncertain or still-referenced blobs are never removed.
