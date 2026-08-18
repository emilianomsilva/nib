# toth-proto

Versioned protobuf definitions for the frozen Toth ETL boundary under
toth.etl.v1. Existing service names, RPC names, field numbers, and meanings are
additive compatibility contracts.

ExtractRequest accepts exactly one source:

- path, for a locally mounted file available to an explicitly trusted ETL
  listener; or
- bounded inline content, the safe choice for a network request.

Responses carry schema/extractor versions, content hash, metadata JSON,
sections, chunks, and typed warnings. The current unary transport cap is 256
MiB for both request and response. The Go host still stages browser uploads
through content-addressed storage before trusted path-based ETL transfer.

The deprecated toth.enrich.v1 proto remains retained for compatibility. New Go
application code must not call it or alter it incidentally.
