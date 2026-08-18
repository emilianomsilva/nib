#!/usr/bin/env bash
# Pinned versions used for generation:
# protoc: libprotoc 3.21.12 (or protoc 3.x / 21+)
# protoc-gen-go: v1.36.5
# protoc-gen-go-grpc: v1.5.1

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

PROTO_SRC="${REPO_ROOT}/crates/proto/proto/etl.proto"
OUT_DIR="${REPO_ROOT}/internal/etlclient/gen/etl"

mkdir -p "${OUT_DIR}"

export PATH="${PATH}:$(go env GOPATH)/bin"

protoc \
  --proto_path="${REPO_ROOT}/crates/proto/proto" \
  --go_out="${OUT_DIR}" \
  --go_opt=paths=source_relative \
  --go_opt=Metl.proto=github.com/toth-rs/toth/internal/etlclient/gen/etl \
  --go-grpc_out="${OUT_DIR}" \
  --go-grpc_opt=paths=source_relative \
  --go-grpc_opt=Metl.proto=github.com/toth-rs/toth/internal/etlclient/gen/etl \
  "${PROTO_SRC}"

echo "ETL protobuf generated successfully in ${OUT_DIR}"
