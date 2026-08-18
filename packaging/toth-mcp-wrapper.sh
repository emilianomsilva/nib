#!/bin/sh
set -eu

DATA_HOME="${XDG_DATA_HOME:-${HOME}/.local/share}"
if [ -z "${TOTH_DATA_DIR:-}" ]; then
  if [ -d "${DATA_HOME}/toth" ]; then
    export TOTH_DATA_DIR="${DATA_HOME}/toth"
  elif [ -d "${DATA_HOME}/com.toth.reference-manager" ]; then
    export TOTH_DATA_DIR="${DATA_HOME}/com.toth.reference-manager"
  else
    export TOTH_DATA_DIR="${DATA_HOME}/toth"
  fi
fi
export TOTH_GUI_PATH="${TOTH_GUI_PATH:-/usr/bin/toth-desktop}"
RUNTIME_DIR="${TOTH_RUNTIME_DIR:-/usr/lib/Toth/runtime}"
export TOTH_RUNTIME_DIR="${TOTH_RUNTIME_DIR:-${RUNTIME_DIR}}"
export TOTH_ANTIWORD_PATH="${TOTH_ANTIWORD_PATH:-${RUNTIME_DIR}/antiword}"
export ANTIWORDHOME="${ANTIWORDHOME:-${RUNTIME_DIR}/antiword-resources}"
exec "${RUNTIME_DIR}/toth" mcp "$@"
