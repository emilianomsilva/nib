#!/usr/bin/env bash
set -euo pipefail

# MVP End-to-End Acceptance Test Harness for Toth
# Tests real Go binaries (toth-api, toth CLI) against the real Rust ETL service (toth-etl-service).

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TEMP_DIR=$(mktemp -d -t toth-mvp-e2e-XXXXXX)
BUILD_DIR="${TEMP_DIR}/bin"
DATA_DIR="${TEMP_DIR}/data"
ETL_DIR="${TEMP_DIR}/etl"

mkdir -p "${BUILD_DIR}" "${DATA_DIR}" "${ETL_DIR}"

API_PORT="${TOTH_HTTP_PORT:-18095}"
ETL_BIND="${TOTH_ETL_BIND:-127.0.0.1:50051}"
ETL_ADDR="${TOTH_ETL_ADDR:-http://${ETL_BIND}}"
ETL_HOST="${ETL_BIND%:*}"
ETL_PORT="${ETL_BIND##*:}"

if [[ "${ETL_HOST}" == "${ETL_BIND}" || -z "${ETL_HOST}" || -z "${ETL_PORT}" ]]; then
    echo "Invalid TOTH_ETL_BIND; expected HOST:PORT: ${ETL_BIND}" >&2
    exit 2
fi

ETL_PID=""
API_PID=""
SECOND_API_PID=""
TEST_FAILED=0

cleanup() {
    local exit_code=$?
    trap - EXIT INT TERM
    echo "--- Cleanup ---"
    for pid in "${SECOND_API_PID}" "${API_PID}" "${ETL_PID}"; do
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

# 1. Build Binaries
log_info "1. Building Rust ETL service and Go binaries..."
export CARGO_BUILD_JOBS=3
(
    cd "${ROOT_DIR}"
    cargo build --locked -p toth-etl --features grpc --bin toth-etl-service
    go build -buildvcs=false -o "${BUILD_DIR}" ./cmd/toth-api ./cmd/toth ./cmd/toth-mcp
)

ETL_BIN="${ROOT_DIR}/target/debug/toth-etl-service"
TOTH_API_BIN="${BUILD_DIR}/toth-api"
TOTH_CLI_BIN="${BUILD_DIR}/toth"

if [[ ! -x "${ETL_BIN}" ]]; then
    echo "Executable toth-etl-service not found at ${ETL_BIN}"
    exit 1
fi

if [[ ! -x "${TOTH_API_BIN}" || ! -x "${TOTH_CLI_BIN}" ]]; then
    echo "Compiled Go binaries not found in ${BUILD_DIR}"
    exit 1
fi

# 2. Start ETL Service
log_info "2. Starting ETL service on ${ETL_BIND}..."
(
    cd "${ETL_DIR}" || exit 1
    TOTH_ETL_BIND="${ETL_BIND}" exec "${ETL_BIN}" > "${TEMP_DIR}/etl.log" 2>&1
) &
ETL_PID=$!

log_info "Waiting for ETL service on ${ETL_HOST}:${ETL_PORT} (polling up to 20s)..."
ETL_READY=0
for i in $(seq 1 40); do
    if nc -z "${ETL_HOST}" "${ETL_PORT}" 2>/dev/null; then
        ETL_READY=1
        break
    fi
    sleep 0.5
done

if [[ "${ETL_READY}" -eq 1 ]]; then
    log_pass "ETL service is listening on ${ETL_HOST}:${ETL_PORT}"
else
    log_fail "ETL service failed to start on ${ETL_HOST}:${ETL_PORT} within 20s"
    cat "${TEMP_DIR}/etl.log" || true
    exit 1
fi

# 3. Start API Service
log_info "3. Starting toth-api service on port ${API_PORT}..."
(
    TOTH_DATA_DIR="${DATA_DIR}" \
    TOTH_HTTP_PORT="${API_PORT}" \
    TOTH_ETL_ADDR="${ETL_ADDR}" \
    TOTH_LOG_FORMAT=json \
    "${TOTH_API_BIN}" > "${TEMP_DIR}/api.log" 2>&1
) &
API_PID=$!

log_info "Waiting for API service /health ready (polling up to 30s)..."
API_READY=0
for i in $(seq 1 60); do
    HEALTH_RESP=$(curl -s "http://127.0.0.1:${API_PORT}/health" || true)
    if echo "${HEALTH_RESP}" | grep -q '"status":"ready"'; then
        API_READY=1
        break
    fi
    sleep 0.5
done

if [[ "${API_READY}" -eq 1 ]]; then
    log_pass "API service is ready"
else
    log_fail "API service failed to become ready on http://127.0.0.1:${API_PORT}/health within 30s"
    cat "${TEMP_DIR}/api.log" || true
    exit 1
fi

# 4. Assertions
log_info "4. Running acceptance assertions..."

# Assertion 4.1: GET /health returns ready and etl_reachable true
HEALTH_BODY=$(curl -s "http://127.0.0.1:${API_PORT}/health")
if echo "${HEALTH_BODY}" | grep -q '"status":"ready"' && echo "${HEALTH_BODY}" | grep -q '"etl_reachable":true'; then
    log_pass "GET /health returned status:ready and etl_reachable:true"
else
    log_fail "GET /health failed: ${HEALTH_BODY}"
fi

# Assertion 4.2: GET /openapi.json returns 200
OPENAPI_CODE=$(curl -s -o /dev/null -w "%{http_code}" "http://127.0.0.1:${API_PORT}/openapi.json")
if [[ "${OPENAPI_CODE}" -eq 200 ]]; then
    log_pass "GET /openapi.json returned HTTP 200"
else
    log_fail "GET /openapi.json returned HTTP ${OPENAPI_CODE}, expected 200"
fi

# Assertion 4.3: POST /ingest
DOC_TITLE="Deterministic Gold Mining E2E Report"
DOC_TEXT="${DOC_TITLE}
Author: MVP Test Suite
Abstract: Comprehensive analysis of deterministic gold mining algorithms in high-throughput environments."
CONTENT_B64=$(printf '%s' "${DOC_TEXT}" | base64 | tr -d '\r\n')

INGEST_HTTP_CODE=$(curl -s -o "${TEMP_DIR}/ingest.json" -w "%{http_code}" -X POST "http://127.0.0.1:${API_PORT}/ingest" \
  -H "Content-Type: application/json" \
  -d "{\"name\":\"mvp_test.txt\",\"content\":\"${CONTENT_B64}\"}")

INGEST_RESP=$(cat "${TEMP_DIR}/ingest.json")

if [[ "${INGEST_HTTP_CODE}" -eq 200 || "${INGEST_HTTP_CODE}" -eq 201 ]]; then
    log_pass "POST /ingest returned HTTP ${INGEST_HTTP_CODE}"
else
    log_fail "POST /ingest returned HTTP ${INGEST_HTTP_CODE}, body: ${INGEST_RESP}"
fi

ITEM_ID=""
if command -v jq >/dev/null 2>&1; then
    ITEM_ID=$(echo "${INGEST_RESP}" | jq -r '.item_id // empty')
else
    ITEM_ID=$(echo "${INGEST_RESP}" | sed -n 's/.*"item_id":\([0-9]*\).*/\1/p')
fi

if [[ -n "${ITEM_ID}" && "${ITEM_ID}" != "null" ]]; then
    log_pass "Captured ingested item ID: ${ITEM_ID}"
else
    log_fail "Failed to capture item ID from ingest response: ${INGEST_RESP}"
fi

# Assertion 4.4: GET /items contains the title
ITEMS_BODY=$(curl -s "http://127.0.0.1:${API_PORT}/items")
if echo "${ITEMS_BODY}" | grep -q "${DOC_TITLE}"; then
    log_pass "GET /items contains ingested document title '${DOC_TITLE}'"
else
    log_fail "GET /items did not contain '${DOC_TITLE}'. Response: ${ITEMS_BODY}"
fi

# Assertion 4.5: POST /search returns at least one match
SEARCH_BODY=$(curl -s -X POST "http://127.0.0.1:${API_PORT}/search" \
  -H "Content-Type: application/json" \
  -d '{"query":"gold mining","scope":"items"}')

if echo "${SEARCH_BODY}" | grep -q '"matches":\[{\?' && echo "${SEARCH_BODY}" | grep -q 'gold mining'; then
    log_pass "POST /search returned matching results for 'gold mining'"
elif echo "${SEARCH_BODY}" | grep -q "${DOC_TITLE}"; then
    log_pass "POST /search returned matching results containing document title"
elif echo "${SEARCH_BODY}" | grep -q '"total_matches":' && ! echo "${SEARCH_BODY}" | grep -q '"total_matches":0'; then
    log_pass "POST /search returned non-zero total matches"
else
    log_fail "POST /search failed to return expected match. Response: ${SEARCH_BODY}"
fi

# Assertion 4.6: GET /metrics contains counters
METRICS_BODY=$(curl -s "http://127.0.0.1:${API_PORT}/metrics")
if echo "${METRICS_BODY}" | grep -q "toth_http_requests_total" && echo "${METRICS_BODY}" | grep -q "toth_ingest_total"; then
    log_pass "GET /metrics contains toth_http_requests_total and toth_ingest_total"
else
    log_fail "GET /metrics missing expected counters. Response snippet: $(echo "${METRICS_BODY}" | head -n 20)"
fi

# Assertion 4.7: Two-writer rejection (API still holds the writer lock)
log_info "Testing two-writer lock rejection..."
SECOND_API_PORT=$((API_PORT + 1))
LOG2="${TEMP_DIR}/api2.log"

set +e
TOTH_DATA_DIR="${DATA_DIR}" \
TOTH_HTTP_PORT="${SECOND_API_PORT}" \
TOTH_ETL_ADDR="${ETL_ADDR}" \
TOTH_LOG_FORMAT=json \
"${TOTH_API_BIN}" > "${LOG2}" 2>&1 &
SECOND_API_PID=$!

SECOND_EXITED=0
for i in $(seq 1 20); do
    if ! kill -0 "${SECOND_API_PID}" 2>/dev/null; then
        SECOND_EXITED=1
        break
    fi
    sleep 0.5
done

wait "${SECOND_API_PID}" 2>/dev/null
SECOND_EXIT_CODE=$?
set -e

LOG2_CONTENT=""
if [[ -f "${LOG2}" ]]; then
    LOG2_CONTENT=$(cat "${LOG2}")
fi

if [[ "${SECOND_EXIT_CODE}" -ne 0 ]] && echo "${LOG2_CONTENT}" | grep -qi "lock"; then
    log_pass "Second API instance rejected with non-zero exit code (${SECOND_EXIT_CODE}) and lock error"
else
    log_fail "Two-writer rejection assertion failed. Exit code: ${SECOND_EXIT_CODE}, Log: ${LOG2_CONTENT}"
fi
SECOND_API_PID=""

# Assertion 4.9: Graceful shutdown
log_info "Testing graceful shutdown (SIGTERM to API and ETL)..."
kill -TERM "${API_PID}"
kill -TERM "${ETL_PID}"

set +e
wait "${API_PID}" 2>/dev/null
API_EXIT_CODE=$?
wait "${ETL_PID}" 2>/dev/null
ETL_EXIT_CODE=$?
set -e

if [[ "${API_EXIT_CODE}" -eq 0 ]]; then
    log_pass "API process exited 0 on SIGTERM"
else
    log_fail "API process failed to exit cleanly on SIGTERM (exit status ${API_EXIT_CODE})"
fi

if [[ "${ETL_EXIT_CODE}" -eq 0 ]]; then
    log_pass "ETL process exited 0 on SIGTERM"
else
    log_fail "ETL process failed to exit cleanly on SIGTERM (exit status ${ETL_EXIT_CODE})"
fi

API_PID=""
ETL_PID=""

# Assertion 4.8: CLI commands (after API released the writer lock)
log_info "Testing CLI commands against the shared data dir..."
STATUS_OUT=$(TOTH_DATA_DIR="${DATA_DIR}" TOTH_ETL_ADDR="${ETL_ADDR}" TOTH_ETL_PATH="${ETL_BIN}" "${TOTH_CLI_BIN}" status --json)
STATUS_EXIT=$?
if [[ "${STATUS_EXIT}" -eq 0 ]] && echo "${STATUS_OUT}" | grep -q "${DATA_DIR}"; then
    log_pass "CLI status --json exited 0 and printed data dir path"
else
    log_fail "CLI status --json failed (exit ${STATUS_EXIT}). Output: ${STATUS_OUT}"
fi

# toth list
LIST_OUT=$(TOTH_DATA_DIR="${DATA_DIR}" TOTH_ETL_ADDR="${ETL_ADDR}" TOTH_ETL_PATH="${ETL_BIN}" "${TOTH_CLI_BIN}" list)
LIST_EXIT=$?
if [[ "${LIST_EXIT}" -eq 0 ]] && echo "${LIST_OUT}" | grep -q "${DOC_TITLE}"; then
    log_pass "CLI list exited 0 and showed ingested item title"
else
    log_fail "CLI list failed (exit ${LIST_EXIT}). Output: ${LIST_OUT}"
fi

# toth --json export <id> -format bibtex
EXPORT_OUT=$(TOTH_DATA_DIR="${DATA_DIR}" TOTH_ETL_ADDR="${ETL_ADDR}" TOTH_ETL_PATH="${ETL_BIN}" "${TOTH_CLI_BIN}" --json export "${ITEM_ID}" -format bibtex)
EXPORT_EXIT=$?
if [[ "${EXPORT_EXIT}" -eq 0 ]] && echo "${EXPORT_OUT}" | grep -q '@' && echo "${EXPORT_OUT}" | grep -q "${DOC_TITLE}"; then
    log_pass "CLI export exited 0 and output contained a bibtex entry with the document title"
else
    log_fail "CLI export failed (exit ${EXPORT_EXIT}). Output: ${EXPORT_OUT}"
fi

# 5. Summary & Exit
echo "=========================================="
if [[ "${TEST_FAILED}" -eq 0 ]]; then
    echo "MVP Acceptance Test Result: PASS"
    exit 0
else
    echo "MVP Acceptance Test Result: FAIL"
    exit 1
fi
