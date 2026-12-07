# Metadata enrichment policy

## Product policy

OpenAlex is Nib's canonical automatic metadata provider. Automatic enrichment
must be low-fan-out: it first determines whether a record is incomplete, then
uses OpenAlex and only targeted fallbacks for unresolved identifier or field
classes. Crossref, PubMed, Semantic Scholar, DBLP, Google Books, and Open
Library are available provider clients, not a parallel “merge everything”
strategy.

Fallback data fills gaps. It must not replace a populated canonical OpenAlex
scalar merely because it differs or is longer. Manual provenance always wins.

## Review and apply semantics

POST /items/{id}/enrichment/preview is a non-mutating comparison. provider=auto
uses the policy above; an explicit provider requests only that provider. A
report must retain current value, candidate, action, source, lock state, and
warnings without exposing credentials or raw provider payloads.

POST /items/{id}/enrichment/apply applies only selected fields from a preview,
checks optimistic versioning and field locks, and records provenance. The item
mutation and its enrichment-run/audit state must commit together or neither
must be reported as applied.

## Operational configuration

The host application loads provider credentials from explicit environment variables or a `.env` file in the data directory:

- `NIB_OPENALEX_EMAIL` and `NIB_OPENALEX_API_KEY`;
- `NIB_SEMANTIC_SCHOLAR_API_KEY`;
- `NIB_PUBMED_API_KEY`;
- `NIB_GOOGLE_BOOKS_API_KEY`; and
- `NIB_CROSSREF_PLUS_TOKEN`.

The cache directory is controlled by `NIB_PROVIDER_CACHE_PATH`. Missing keys
use unauthenticated provider behavior where supported; they do not cause
parallel provider fan-out. Traces redact credential query parameters and
provider failures become safe provider warnings when existing metadata can be
preserved.

The implementation provides:

- explicit unavailable-client, missing-item, invalid-request, preview, and
  selected-apply behavior;
- deterministic targeted fallback ordering; and
- atomic item/provenance/enrichment-run apply persistence.

Provider failures are warnings only when the requested workflow can preserve
valid existing metadata. They never produce a successful no-op/apply record.
