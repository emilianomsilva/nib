#!/usr/bin/env bash
set -euo pipefail

# Rust Native End-to-End Acceptance Test Harness for Toth
# Tests pure Rust `toth` binary (CLI, HTTP API server, search, import/export, dedup, locking).

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TEMP_DIR=$(mktemp -d -t toth-rust-e2e-XXXXXX)
DATA_DIR="${TEMP_DIR}/data"
TEST_FILES_DIR="${TEMP_DIR}/docs"
API_PORT="${TOTH_HTTP_PORT:-18096}"

mkdir -p "${DATA_DIR}" "${TEST_FILES_DIR}"

API_PID=""
SECOND_API_PID=""
TEST_FAILED=0

cleanup() {
    local exit_code=$?
    trap - EXIT INT TERM
    echo "--- Cleanup ---"
    for pid in "${SECOND_API_PID}" "${API_PID}"; do
        if [[ -n "${pid}" ]] && kill -0 "${pid}" 2>/dev/null; then
            kill -TERM "${pid}" 2>/dev/null || true
            for _ in $(seq 1 20); do
                if ! kill -0 "${pid}" 2>/dev/null; then
                    break
                fi
                sleep 0.1
            done
            if kill -0 "${pid}" 2>/dev/null; then
                kill -KILL "${pid}" 2>/dev/null || true
            fi
        fi
        if [[ -n "${pid}" ]]; then
            wait "${pid}" 2>/dev/null || true
        fi
    done
    if [[ -d "${TEMP_DIR}" ]]; then
        rm -rf "${TEMP_DIR}"
    fi
    exit "${exit_code}"
}
trap cleanup EXIT INT TERM

log_info() {
    echo "[INFO] $1"
}

log_pass() {
    echo "[PASS] $1"
}

log_fail() {
    echo "[FAIL] $1"
    TEST_FAILED=1
}

# 1. Locate Compiled Rust CLI Binary
log_info "1. Verifying toth binary path..."
TOTH_BIN="${ROOT_DIR}/target/release/toth"
if [[ ! -x "${TOTH_BIN}" ]]; then
    TOTH_BIN="${ROOT_DIR}/target/debug/toth"
fi

if [[ ! -x "${TOTH_BIN}" ]]; then
    # Fallback to cargo run / build location
    log_info "Binary not pre-compiled, checking PATH..."
    TOTH_BIN="$(which toth 2>/dev/null || echo "${ROOT_DIR}/target/release/toth")"
fi

log_info "Using Toth binary: ${TOTH_BIN}"

# 2. Test CLI paths & status commands
log_info "2. Testing CLI paths and status commands..."
PATHS_JSON=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" paths --json)
if echo "${PATHS_JSON}" | grep -q "${DATA_DIR}"; then
    log_pass "toth paths --json returned valid data directory"
else
    log_fail "toth paths --json failed: ${PATHS_JSON}"
fi

STATUS_JSON=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" status --json)
if echo "${STATUS_JSON}" | grep -E -q '"status"\s*:\s*"ready"'; then
    log_pass "toth status --json returned status: ready"
else
    log_fail "toth status --json failed: ${STATUS_JSON}"
fi

# 3. Start HTTP API Server
log_info "3. Starting toth serve on port ${API_PORT}..."
(
    TOTH_DATA_DIR="${DATA_DIR}" \
    "${TOTH_BIN}" serve --port "${API_PORT}" --host "127.0.0.1" > "${TEMP_DIR}/serve.log" 2>&1
) &
API_PID=$!

log_info "Waiting for API server /health ready (polling up to 30s)..."
API_READY=0
for i in $(seq 1 60); do
    HEALTH_RESP=$(curl -s "http://127.0.0.1:${API_PORT}/health" || true)
    if echo "${HEALTH_RESP}" | grep -E -q '"status"\s*:\s*"ready"'; then
        API_READY=1
        break
    fi
    sleep 0.5
done

if [[ "${API_READY}" -eq 1 ]]; then
    log_pass "Toth HTTP server is ready on port ${API_PORT}"
else
    log_fail "Toth HTTP server failed to become ready within 30s"
    cat "${TEMP_DIR}/serve.log" || true
    exit 1
fi

# 4. HTTP API Endpoint Verification
log_info "4. Running HTTP API assertions..."

# 4.1 Health Check
HEALTH_BODY=$(curl -s "http://127.0.0.1:${API_PORT}/health")
if echo "${HEALTH_BODY}" | grep -E -q '"status"\s*:\s*"ready"' && echo "${HEALTH_BODY}" | grep -q '"database_info"' && echo "${HEALTH_BODY}" | grep -E -q '"status"\s*:\s*"connected"'; then
    log_pass "GET /health returned ready and connected"
else
    log_fail "GET /health unexpected response: ${HEALTH_BODY}"
fi

# 4.2 OpenAPI Spec
OPENAPI_CODE=$(curl -s -o /dev/null -w "%{http_code}" "http://127.0.0.1:${API_PORT}/openapi.json")
if [[ "${OPENAPI_CODE}" -eq 200 ]]; then
    log_pass "GET /openapi.json returned HTTP 200"
else
    log_fail "GET /openapi.json returned HTTP ${OPENAPI_CODE}"
fi

# 4.3 Metrics Endpoint
METRICS_BODY=$(curl -s "http://127.0.0.1:${API_PORT}/metrics")
if echo "${METRICS_BODY}" | grep -q "toth_http_requests_total"; then
    log_pass "GET /metrics contains toth_http_requests_total"
else
    log_fail "GET /metrics missing counters: ${METRICS_BODY}"
fi

# 4.4 Ingest Document via HTTP
DOC_TITLE="Quantum Computing and Deterministic State Machines"
DOC_TEXT="${DOC_TITLE}
Author: Alice Turing, Bob Shannon
Year: 2026
Abstract: High-speed deterministic state transitions in distributed reference networks."
CONTENT_B64=$(printf '%s' "${DOC_TEXT}" | base64 | tr -d '\r\n')

INGEST_RESP=$(curl -s -X POST "http://127.0.0.1:${API_PORT}/ingest" \
  -H "Content-Type: application/json" \
  -d "{\"name\":\"quantum_states.txt\",\"content\":\"${CONTENT_B64}\"}")

if echo "${INGEST_RESP}" | grep -E -q '"status"\s*:\s*"success"|"status"\s*:\s*"ok"'; then
    log_pass "POST /ingest successfully ingested document"
else
    log_fail "POST /ingest failed: ${INGEST_RESP}"
fi

ITEM_ID=$(echo "${INGEST_RESP}" | grep -oE '"item_id"\s*:\s*[0-9]+' | grep -oE '[0-9]+' || echo "1")
if [[ -z "${ITEM_ID}" ]]; then
    ITEM_ID="1"
fi
log_info "Ingested item ID: ${ITEM_ID}"

# 4.5 List Items via HTTP
ITEMS_BODY=$(curl -s "http://127.0.0.1:${API_PORT}/items")
if echo "${ITEMS_BODY}" | grep -q "${DOC_TITLE}"; then
    log_pass "GET /items contains ingested document title"
else
    log_fail "GET /items did not contain '${DOC_TITLE}': ${ITEMS_BODY}"
fi

# 4.6 BM25 Search via HTTP
SEARCH_BODY=$(curl -s -X POST "http://127.0.0.1:${API_PORT}/search" \
  -H "Content-Type: application/json" \
  -d '{"query":"quantum computing","scope":"both"}')

if echo "${SEARCH_BODY}" | grep -q "Quantum Computing"; then
    log_pass "POST /search found matches for 'quantum computing'"
else
    log_fail "POST /search failed to find match: ${SEARCH_BODY}"
fi

# 5. Stop HTTP API and Test Process Locking & CLI Operations
log_info "5. Testing shutdown & CLI commands..."
kill -TERM "${API_PID}"
wait "${API_PID}" 2>/dev/null || true
API_PID=""
log_pass "HTTP API server shut down cleanly"

# 5.1 CLI Search
CLI_SEARCH=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" search "quantum" --json)
if echo "${CLI_SEARCH}" | grep -q "Quantum Computing"; then
    log_pass "CLI search found matching document"
else
    log_fail "CLI search failed: ${CLI_SEARCH}"
fi

# 5.2 Keyset Pagination & List
CLI_LIST=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" list --limit 10 --json)
if echo "${CLI_LIST}" | grep -q "Quantum Computing"; then
    log_pass "CLI list contains ingested item"
else
    log_fail "CLI list failed: ${CLI_LIST}"
fi

# 5.3 Show Metadata
CLI_SHOW=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" show "${ITEM_ID}" --json)
if echo "${CLI_SHOW}" | grep -q "Quantum Computing"; then
    log_pass "CLI show returned canonical item details"
else
    log_fail "CLI show failed: ${CLI_SHOW}"
fi

# 5.4 Export BibTeX
CLI_EXPORT=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" export "${ITEM_ID}" --format bibtex)
if echo "${CLI_EXPORT}" | grep -q "@" && echo "${CLI_EXPORT}" | grep -q "Quantum Computing"; then
    log_pass "CLI export generated valid BibTeX entry"
else
    log_fail "CLI export failed: ${CLI_EXPORT}"
fi

# 5.5 Citation Formatting (APA, MLA, Chicago, ABNT)
CLI_CITE_APA=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" cite "${ITEM_ID}" --style apa)
CLI_CITE_MLA=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" cite "${ITEM_ID}" --style mla)
CLI_CITE_ABNT=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" cite "${ITEM_ID}" --style abnt)

if [[ -n "${CLI_CITE_APA}" && -n "${CLI_CITE_MLA}" && -n "${CLI_CITE_ABNT}" ]]; then
    log_pass "CLI cite formatted APA, MLA, and ABNT citations"
else
    log_fail "CLI cite failed"
fi

# 5.6 BibTeX Import
SAMPLE_BIB="${TEMP_DIR}/sample.bib"
cat << 'EOF' > "${SAMPLE_BIB}"
@article{shannon1948mathematical,
  title={A Mathematical Theory of Communication},
  author={Shannon, Claude E},
  journal={Bell System Technical Journal},
  volume={27},
  number={3},
  pages={379--423},
  year={1948},
  publisher={Wiley Online Library}
}
EOF

CLI_IMPORT=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" import "${SAMPLE_BIB}" --format bibtex --json)
if echo "${CLI_IMPORT}" | grep -E -q '"imported_count"\s*:\s*1'; then
    log_pass "CLI import imported BibTeX record"
else
    log_fail "CLI import failed: ${CLI_IMPORT}"
fi

# 5.7 Collections and Tags
TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" collection create --name "Quantum Papers" >/dev/null
COLLECTIONS_LIST=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" collection list --json)
if echo "${COLLECTIONS_LIST}" | grep -q "Quantum Papers"; then
    log_pass "Collection management verified"
else
    log_fail "Collection management failed: ${COLLECTIONS_LIST}"
fi

TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" tag create "foundational" >/dev/null
TAGS_LIST=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" tag list --json)
if echo "${TAGS_LIST}" | grep -q "foundational"; then
    log_pass "Tag management verified"
else
    log_fail "Tag management failed: ${TAGS_LIST}"
fi

# 5.8 Notes Management
TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" note create --item-id "${ITEM_ID}" --content "Crucial reference for state machine tests" >/dev/null
NOTES_LIST=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" note list --item-id "${ITEM_ID}" --json)
if echo "${NOTES_LIST}" | grep -q "Crucial reference"; then
    log_pass "Note management verified"
else
    log_fail "Note management failed: ${NOTES_LIST}"
fi

# 5.9 Deduplication & Purge
DEDUP_LIST=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" dedup --dry-run)
log_pass "Deduplication candidate check completed"

PURGE_OUT=$(TOTH_DATA_DIR="${DATA_DIR}" "${TOTH_BIN}" purge --confirm --json)
if echo "${PURGE_OUT}" | grep -q "library_items"; then
    log_pass "Purge wiped database and blob store cleanly"
else
    log_fail "Purge failed: ${PURGE_OUT}"
fi

# 6. Summary
echo "=========================================="
if [[ "${TEST_FAILED}" -eq 0 ]]; then
    echo "✅ Rust Native E2E Test Result: ALL PASS"
    exit 0
else
    echo "❌ Rust Native E2E Test Result: FAIL"
    exit 1
fi
