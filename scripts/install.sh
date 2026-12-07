#!/usr/bin/env bash
# Nib local installer — incremental build + user-space installation + update.
#
# Installs the unified `nib` CLI/server binary (with embedded web UI), the
# `nib-desktop` Tauri desktop app (canonical interface), and the `nib-mcp`
# launcher into $PREFIX. No .deb/.exe packaging is involved; re-running the
# script after pulling new sources performs an in-place update, preserving
# the user data directory.
#
# Usage:
#   ./scripts/install.sh                Install or update Nib (prefix: ~/.local)
#   ./scripts/install.sh --prefix /opt/nib
#   ./scripts/install.sh --with-frontend  Force a fresh frontend bundle build
#   ./scripts/install.sh --skip-desktop   Skip the Tauri desktop build (no webkit2gtk)
#   ./scripts/install.sh --uninstall    Remove the local installation
#   ./scripts/install.sh --help
#
# Install layout: $PREFIX/bin/{nib,nib-desktop,nib-mcp}, runtime under
# $PREFIX/lib/nib/runtime (antiword support files).

set -Eeuo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

PREFIX="${PREFIX:-${HOME}/.local}"
WITH_FRONTEND=0
SKIP_DESKTOP=0
DO_UNINSTALL=0

usage() {
    sed -n '2,16p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
    exit 0
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prefix) PREFIX="${2:?--prefix requires a path}"; shift 2 ;;
        --with-frontend) WITH_FRONTEND=1; shift ;;
        --skip-desktop) SKIP_DESKTOP=1; shift ;;
        --uninstall) DO_UNINSTALL=1; shift ;;
        --help|-h) usage ;;
        *) echo "unknown option: $1" >&2; usage >&2 ;;
    esac
done

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "${ROOT_DIR}/crates/cli/Cargo.toml" | head -1)"
if [[ -z "${VERSION}" ]]; then
    echo "error: could not read version from crates/cli/Cargo.toml" >&2
    exit 1
fi

BIN_DIR="${PREFIX}/bin"
RUNTIME_DIR="${PREFIX}/lib/nib/runtime"
ICON_DIR="${PREFIX}/share/icons/hicolor"
APPS_DIR="${PREFIX}/share/applications"
PIXMAPS_DIR="${PREFIX}/share/pixmaps"
ICON_SOURCE="${ROOT_DIR}/packaging/icons/nib.png"
ICON_SIZES=(32 48 64 128 256 512)

require_command() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "error: required command not found: $1" >&2
        exit 1
    fi
}

uninstall() {
    echo "[uninstall] Removing Nib from ${PREFIX}..."
    rm -f "${BIN_DIR}/nib" "${BIN_DIR}/nib-desktop" "${BIN_DIR}/nib-mcp"
    rm -rf "${PREFIX}/lib/nib"
    rm -f "${APPS_DIR}/nib.desktop"
    for size in "${ICON_SIZES[@]}"; do
        rm -f "${ICON_DIR}/${size}x${size}/apps/nib.png"
    done
    rm -f "${PIXMAPS_DIR}/nib.png"
    echo "[uninstall] Done. User data in \${NIB_DATA_DIR:-~/.local/share/nib} was preserved."
    exit 0
}

if [[ "${DO_UNINSTALL}" -eq 1 ]]; then
    uninstall
fi

echo "== Nib ${VERSION} local installer =="
echo "   prefix: ${PREFIX}"

# ── 1. Frontend bundle (embedded by rust_embed) ────────────────────────────
if [[ "${WITH_FRONTEND}" -eq 1 || ! -s "${ROOT_DIR}/frontend/dist/index.html" ]]; then
    echo "[build] Producing frontend bundle..."
    require_command npm
    (cd "${ROOT_DIR}/frontend" && npm ci && npm run build)
else
    echo "[build] Frontend bundle up to date (use --with-frontend to rebuild)."
fi

# ── 2. Incremental Rust build ──────────────────────────────────────────────
require_command cargo
# Force re-embedding of the frontend bundle: tauri-build does not track
# frontend/dist changes, so clean the embedding crates (release profile).
echo "[build] cargo clean -p nib-httpapi -p nib-desktop --release (re-embed frontend)..."
(cd "${ROOT_DIR}" && cargo clean -p nib-httpapi -p nib-desktop --release)
echo "[build] cargo build --release (incremental)..."
(cd "${ROOT_DIR}" && cargo build --release --locked -p nib-cli --bin nib)

if [[ "${SKIP_DESKTOP}" -eq 0 ]]; then
    if command -v pkg-config >/dev/null 2>&1 && pkg-config --exists webkit2gtk-4.1; then
        echo "[build] cargo build --release nib-desktop (Tauri)..."
        (cd "${ROOT_DIR}" && cargo build --release --locked -p nib-desktop)
    else
        echo "[build] webkit2gtk-4.1 not found; skipping nib-desktop (use --skip-desktop to silence)."
        SKIP_DESKTOP=1
    fi
fi

# ── 3. Install / update ────────────────────────────────────────────────────
mkdir -p "${BIN_DIR}" "${RUNTIME_DIR}" "${APPS_DIR}" "${PIXMAPS_DIR}"
for size in "${ICON_SIZES[@]}"; do
    mkdir -p "${ICON_DIR}/${size}x${size}/apps"
done

# Generate the hicolor app icons at exact theme sizes from the 512px source
# PNG (each theme size gets a properly downscaled copy; some launchers reject
# oversized icons in the 32/64 slots).
if command -v convert >/dev/null 2>&1; then
    for size in "${ICON_SIZES[@]}"; do
        convert "${ICON_SOURCE}" -resize "${size}x${size}" \
            "${ICON_DIR}/${size}x${size}/apps/nib.png"
    done
else
    for size in "${ICON_SIZES[@]}"; do
        install -m 644 "${ICON_SOURCE}" "${ICON_DIR}/${size}x${size}/apps/nib.png"
    done
fi
install -m 644 "${ICON_SOURCE}" "${PIXMAPS_DIR}/nib.png"

PREVIOUS=""
if [[ -x "${BIN_DIR}/nib" ]]; then
    PREVIOUS="$("${BIN_DIR}/nib" --version 2>/dev/null | awk '{print $2}')" || true
fi

install -m 755 "${ROOT_DIR}/target/release/nib" "${BIN_DIR}/nib"
cat > "${BIN_DIR}/nib-mcp" <<SH
#!/bin/sh
exec "${BIN_DIR}/nib" mcp "\$@"
SH
chmod 755 "${BIN_DIR}/nib-mcp"

if [[ "${SKIP_DESKTOP}" -eq 0 ]]; then
    install -m 755 "${ROOT_DIR}/target/release/nib-desktop" "${BIN_DIR}/nib-desktop"
    # Antiword support files, when available, so desktop-side DOC extraction works.
    if command -v antiword >/dev/null 2>&1; then
        ANTIWORD_BIN="$(command -v antiword)"
        install -m 755 "${ANTIWORD_BIN}" "${RUNTIME_DIR}/antiword"
        for home in "$(dirname "${ANTIWORD_BIN}")/antiword-resources" \
            "$(dirname "${ANTIWORD_BIN}")/Resources" /usr/share/antiword; do
            if [[ -d "${home}" ]]; then
                cp -r "${home}/." "${RUNTIME_DIR}/antiword-resources"
                break
            fi
        done
    fi
    install -m 644 "${ROOT_DIR}/packaging/nib.desktop" "${APPS_DIR}/nib.desktop"
fi

# Refresh icon/desktop databases so GNOME Shell and the dock pick up the
# icon and StartupWMClass immediately (no logout needed to pin to the
# Ubuntu side panel).
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -f -t "${ICON_DIR}" || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "${APPS_DIR}" || true
fi

# ── 4. Result ──────────────────────────────────────────────────────────────
if [[ -n "${PREVIOUS}" ]]; then
    if [[ "${PREVIOUS}" == "${VERSION}" ]]; then
        echo "[update] Nib ${VERSION} reinstalled (identical version)."
    else
        echo "[update] Nib updated: ${PREVIOUS} -> ${VERSION}."
    fi
else
    echo "[install] Nib ${VERSION} installed."
fi
echo "   Desktop:   ${BIN_DIR}/nib-desktop   (canonical interface)"
echo "   CLI/server: ${BIN_DIR}/nib   (headless: nib serve; browser: nib serve --open)"
echo "   MCP:       ${BIN_DIR}/nib-mcp"
echo "   Data dir:  \${NIB_DATA_DIR:-~/.local/share/nib} (untouched)"
echo "   Re-run this script after pulling new sources to update."
