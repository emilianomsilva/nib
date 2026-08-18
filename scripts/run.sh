#!/usr/bin/env bash
set -Eeuo pipefail

# Start the complete local Toth application:
#   Rust ETL service -> Go API -> browser frontend
#
# The script stays in the foreground and owns all three processes. Press
# Ctrl-C to stop them cleanly.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

usage() {
    cat <<'EOF'
Usage: ./scripts/run.sh [--no-build]

Starts the Toth ETL service, Go API, and browser frontend.

Environment overrides:
  TOTH_DATA_DIR       Persistent data directory (default: ./data)
  TOTH_HTTP_PORT      API port (default: 8095)
  TOTH_HTTP_HOST      API bind host (default: 127.0.0.1)
  TOTH_ETL_BIND       ETL bind address (default: 127.0.0.1:50051)
  TOTH_ETL_ADDR       API address for ETL (default: http://127.0.0.1:50051)
  TOTH_ETL_MAX_CONCURRENT
                      Maximum concurrent CPU-bound ETL extractions (default: 1)
  TOTH_UI_HOST        Frontend bind host (default: 127.0.0.1)
  TOTH_UI_PORT        Frontend port (default: 4173)
  TOTH_API_URL        Frontend proxy target (default: http://127.0.0.1:<API port>)
  TOTH_LOG_DIR        Service log directory (default: <data>/logs)
  TOTH_RUNTIME_DIR    Temporary runtime/build directory (default: /tmp/toth-run)
  TOTH_GOCACHE        Go build cache (default: <runtime>/go-cache)

Examples:
  ./scripts/run.sh
  TOTH_DATA_DIR="$HOME/.local/share/toth" ./scripts/run.sh
  TOTH_HTTP_PORT=9000 TOTH_UI_PORT=4173 ./scripts/run.sh
  ./scripts/run.sh --no-build
EOF
}

SKIP_BUILD=0
case "${1:-}" in
    "") ;;
    --no-build) SKIP_BUILD=1 ;;
    --help|-h) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;;
esac

require_command() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "ERROR: required command not found: $1" >&2
        exit 1
    fi
}

require_command cargo
require_command go
require_command node
require_command npm
require_command curl

DATA_DIR="${TOTH_DATA_DIR:-${ROOT_DIR}/data}"
API_HOST="${TOTH_HTTP_HOST:-127.0.0.1}"
API_PORT="${TOTH_HTTP_PORT:-8095}"
ETL_BIND="${TOTH_ETL_BIND:-127.0.0.1:50051}"
ETL_PORT="${ETL_BIND##*:}"
ETL_ADDR="${TOTH_ETL_ADDR:-http://127.0.0.1:${ETL_PORT}}"
UI_HOST="${TOTH_UI_HOST:-127.0.0.1}"
UI_PORT="${TOTH_UI_PORT:-4173}"
API_BROWSER_HOST="${API_HOST}"
case "${API_BROWSER_HOST}" in
    0.0.0.0|::|\[::\]) API_BROWSER_HOST="127.0.0.1" ;;
esac
UI_BROWSER_HOST="${UI_HOST}"
case "${UI_BROWSER_HOST}" in
    0.0.0.0|::|\[::\]) UI_BROWSER_HOST="127.0.0.1" ;;
esac
API_URL="${TOTH_API_URL:-http://${API_BROWSER_HOST}:${API_PORT}}"
LOG_DIR="${TOTH_LOG_DIR:-${DATA_DIR}/logs}"
RUNTIME_DIR="${TOTH_RUNTIME_DIR:-${TMPDIR:-/tmp}/toth-run}"
GO_CACHE="${TOTH_GOCACHE:-${RUNTIME_DIR}/go-cache}"
BUILD_DIR="${ROOT_DIR}/target/run"
ETL_BIN="${TOTH_ETL_BIN:-${ROOT_DIR}/target/debug/toth-etl-service}"
API_BIN="${TOTH_API_BIN:-${BUILD_DIR}/toth-api}"

mkdir -p "${DATA_DIR}" "${LOG_DIR}" "${RUNTIME_DIR}" "${BUILD_DIR}" "${GO_CACHE}"

if [[ ! "${ETL_BIND}" =~ ^[^:]+:[0-9]+$ ]]; then
    echo "ERROR: TOTH_ETL_BIND must look like 127.0.0.1:50051; got ${ETL_BIND}" >&2
    exit 2
fi

if [[ "${API_PORT}" -lt 1 || "${API_PORT}" -gt 65535 || "${UI_PORT}" -lt 1 || "${UI_PORT}" -gt 65535 ]]; then
    echo "ERROR: TOTH_HTTP_PORT and TOTH_UI_PORT must be between 1 and 65535" >&2
    exit 2
fi

if [[ "${SKIP_BUILD}" -eq 0 ]]; then
    echo "Building ETL service..."
    (cd "${ROOT_DIR}" && CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}" cargo build --locked -p toth-etl --features grpc --bin toth-etl-service)

    echo "Building Go API..."
    (cd "${ROOT_DIR}" && GOCACHE="${GO_CACHE}" go build -buildvcs=false -o "${API_BIN}" ./cmd/toth-api)
fi

if [[ ! -x "${ETL_BIN}" ]]; then
    echo "ERROR: ETL binary not found: ${ETL_BIN}" >&2
    echo "Run without --no-build or set TOTH_ETL_BIN." >&2
    exit 1
fi

if [[ ! -x "${API_BIN}" ]]; then
    echo "ERROR: API binary not found: ${API_BIN}" >&2
    echo "Run without --no-build or set TOTH_API_BIN." >&2
    exit 1
fi

ETL_PID=""
API_PID=""
UI_PID=""

stop_process() {
    local pid="$1"
    if [[ -n "${pid}" ]] && kill -0 "${pid}" 2>/dev/null; then
        kill "${pid}" 2>/dev/null || true
    fi
}

cleanup() {
    local status=$?
    trap - EXIT INT TERM
    stop_process "${UI_PID}"
    stop_process "${API_PID}"
    stop_process "${ETL_PID}"
    wait "${UI_PID}" "${API_PID}" "${ETL_PID}" 2>/dev/null || true
    exit "${status}"
}

handle_signal() {
    echo
    echo "Stopping Toth..."
    exit 0
}

trap cleanup EXIT
trap handle_signal INT TERM

wait_for_port() {
    local address="$1"
    local host="${address%:*}"
    local port="${address##*:}"
    local attempt

    for attempt in $(seq 1 60); do
        if command -v nc >/dev/null 2>&1; then
            if nc -z "${host}" "${port}" >/dev/null 2>&1; then
                return 0
            fi
        elif (exec 3<>"/dev/tcp/${host}/${port}") 2>/dev/null; then
            exec 3>&-
            return 0
        fi
        if ! kill -0 "$2" 2>/dev/null; then
            return 1
        fi
        sleep 0.5
    done
    return 1
}

wait_for_api() {
    local attempt
    local body
    for attempt in $(seq 1 60); do
        body="$(curl --silent --show-error --max-time 2 "http://${API_BROWSER_HOST}:${API_PORT}/health" 2>/dev/null || true)"
        if grep -Eq '"status"[[:space:]]*:[[:space:]]*"ready"' <<<"${body}"; then
            return 0
        fi
        if ! kill -0 "${API_PID}" 2>/dev/null; then
            return 1
        fi
        sleep 0.5
    done
    return 1
}

wait_for_ui() {
    local attempt
    for attempt in $(seq 1 60); do
        if curl --fail --silent --max-time 2 "http://${UI_BROWSER_HOST}:${UI_PORT}/" >/dev/null 2>&1; then
            return 0
        fi
        if ! kill -0 "${UI_PID}" 2>/dev/null; then
            return 1
        fi
        sleep 0.5
    done
    return 1
}

echo "Starting ETL service on ${ETL_BIND}..."
(
    cd "${ROOT_DIR}"
    TOTH_ETL_BIND="${ETL_BIND}" \
    TOTH_ETL_ALLOW_REMOTE_BIND="${TOTH_ETL_ALLOW_REMOTE_BIND:-false}" \
    TOTH_ETL_ALLOW_REMOTE_PATH_ACCESS="${TOTH_ETL_ALLOW_REMOTE_PATH_ACCESS:-false}" \
    TOTH_ETL_MAX_CONCURRENT="${TOTH_ETL_MAX_CONCURRENT:-1}" \
    exec "${ETL_BIN}"
) >>"${LOG_DIR}/etl.log" 2>&1 &
ETL_PID=$!

if ! wait_for_port "${ETL_BIND}" "${ETL_PID}"; then
    echo "ERROR: ETL service did not become ready. See ${LOG_DIR}/etl.log" >&2
    exit 1
fi

echo "Starting Go API on http://${API_HOST}:${API_PORT}..."
(
    cd "${ROOT_DIR}"
    TOTH_DATA_DIR="${DATA_DIR}" \
    TOTH_HTTP_HOST="${API_HOST}" \
    TOTH_HTTP_PORT="${API_PORT}" \
    TOTH_ETL_ADDR="${ETL_ADDR}" \
    exec "${API_BIN}"
) >>"${LOG_DIR}/api.log" 2>&1 &
API_PID=$!

if ! wait_for_api; then
    echo "ERROR: Go API did not become ready. See ${LOG_DIR}/api.log" >&2
    exit 1
fi

echo "Starting frontend on http://${UI_HOST}:${UI_PORT}..."
(
    cd "${ROOT_DIR}/frontend"
    TOTH_API_URL="${API_URL}" \
    TOTH_UI_HOST="${UI_HOST}" \
    TOTH_UI_PORT="${UI_PORT}" \
    exec npm run dev
) >>"${LOG_DIR}/frontend.log" 2>&1 &
UI_PID=$!

if ! wait_for_ui; then
    echo "ERROR: frontend did not become ready. See ${LOG_DIR}/frontend.log" >&2
    exit 1
fi

cat <<EOF

Toth is running.

  Frontend: http://${UI_HOST}:${UI_PORT}
  API:      http://${API_HOST}:${API_PORT}
  ETL:      ${ETL_BIND}
  Data:     ${DATA_DIR}
  Logs:     ${LOG_DIR}

Press Ctrl-C to stop all services.
EOF

while true; do
    if ! kill -0 "${ETL_PID}" 2>/dev/null; then
        echo "ERROR: ETL service stopped. See ${LOG_DIR}/etl.log" >&2
        exit 1
    fi
    if ! kill -0 "${API_PID}" 2>/dev/null; then
        echo "ERROR: Go API stopped. See ${LOG_DIR}/api.log" >&2
        exit 1
    fi
    if ! kill -0 "${UI_PID}" 2>/dev/null; then
        echo "ERROR: frontend stopped. See ${LOG_DIR}/frontend.log" >&2
        exit 1
    fi
    sleep 2
done
