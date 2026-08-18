#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

VERSION="${1:-0.1.0}"
ARCH="$(dpkg --print-architecture 2>/dev/null || echo "amd64")"
PKG_NAME="toth"
DEB_NAME="${PKG_NAME}_${VERSION}_${ARCH}.deb"
DIST_DIR="${ROOT_DIR}/dist"
STAGE_DIR="${ROOT_DIR}/target/debian/${PKG_NAME}_${VERSION}_${ARCH}"

echo "[INFO] Building Toth release binary..."
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}"
cargo build --release -p toth-cli --bin toth --manifest-path "${ROOT_DIR}/Cargo.toml"

echo "[INFO] Preparing Debian package staging layout in ${STAGE_DIR}..."
rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}/DEBIAN"
mkdir -p "${STAGE_DIR}/usr/bin"
mkdir -p "${STAGE_DIR}/usr/share/applications"
mkdir -p "${STAGE_DIR}/usr/share/icons/hicolor/32x32/apps"
mkdir -p "${STAGE_DIR}/usr/share/icons/hicolor/64x64/apps"
mkdir -p "${STAGE_DIR}/usr/share/icons/hicolor/128x128/apps"
mkdir -p "${STAGE_DIR}/usr/share/icons/hicolor/512x512/apps"
mkdir -p "${STAGE_DIR}/usr/share/doc/toth"

# 1. Install binaries and compatibility shortcuts
install -m 755 "${ROOT_DIR}/target/release/toth" "${STAGE_DIR}/usr/bin/toth"
strip --strip-unneeded "${STAGE_DIR}/usr/bin/toth" || true

# MCP executable shortcut
cat <<'SH' > "${STAGE_DIR}/usr/bin/toth-mcp"
#!/bin/sh
exec /usr/bin/toth mcp "$@"
SH
chmod 755 "${STAGE_DIR}/usr/bin/toth-mcp"

# Legacy toth-desktop backward-compatibility shortcut
cat <<'SH' > "${STAGE_DIR}/usr/bin/toth-desktop"
#!/bin/sh
exec /usr/bin/toth serve --open "$@"
SH
chmod 755 "${STAGE_DIR}/usr/bin/toth-desktop"

# 2. Desktop entry
install -m 644 "${ROOT_DIR}/packaging/toth.desktop" "${STAGE_DIR}/usr/share/applications/toth.desktop"

# 3. Icons
if [ -f "${ROOT_DIR}/frontend/src-tauri/icons/32x32.png" ]; then
  install -m 644 "${ROOT_DIR}/frontend/src-tauri/icons/32x32.png" "${STAGE_DIR}/usr/share/icons/hicolor/32x32/apps/toth.png"
fi
if [ -f "${ROOT_DIR}/frontend/src-tauri/icons/64x64.png" ]; then
  install -m 644 "${ROOT_DIR}/frontend/src-tauri/icons/64x64.png" "${STAGE_DIR}/usr/share/icons/hicolor/64x64/apps/toth.png"
fi
if [ -f "${ROOT_DIR}/frontend/src-tauri/icons/128x128.png" ]; then
  install -m 644 "${ROOT_DIR}/frontend/src-tauri/icons/128x128.png" "${STAGE_DIR}/usr/share/icons/hicolor/128x128/apps/toth.png"
fi
if [ -f "${ROOT_DIR}/frontend/src-tauri/icons/icon.png" ]; then
  install -m 644 "${ROOT_DIR}/frontend/src-tauri/icons/icon.png" "${STAGE_DIR}/usr/share/icons/hicolor/512x512/apps/toth.png"
fi

# 4. Documentation & Copyright
if [ -f "${ROOT_DIR}/README.md" ]; then
  install -m 644 "${ROOT_DIR}/README.md" "${STAGE_DIR}/usr/share/doc/toth/README"
fi
cat <<SH > "${STAGE_DIR}/usr/share/doc/toth/copyright"
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: toth
Source: https://github.com/toth-rs/toth

Files: *
Copyright: 2026 Toth Contributors
License: AGPL-3.0-or-later
SH

# 5. Maintainer maintainer scripts (postinst, postrm) for seamless in-place upgrades
cat <<'SH' > "${STAGE_DIR}/DEBIAN/postinst"
#!/bin/sh
set -e

case "$1" in
    configure)
        # Clean up legacy /usr/lib/Toth directory from old Go/Tauri builds if present
        if [ -d /usr/lib/Toth ]; then
            rm -rf /usr/lib/Toth 2>/dev/null || true
        fi

        # Update desktop application database and icon caches
        if which update-desktop-database >/dev/null 2>&1; then
            update-desktop-database -q /usr/share/applications || true
        fi
        if which gtk-update-icon-cache >/dev/null 2>&1; then
            gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
        fi
        ;;
esac

exit 0
SH
chmod 755 "${STAGE_DIR}/DEBIAN/postinst"

cat <<'SH' > "${STAGE_DIR}/DEBIAN/postrm"
#!/bin/sh
set -e

case "$1" in
    remove|purge|upgrade)
        if which update-desktop-database >/dev/null 2>&1; then
            update-desktop-database -q /usr/share/applications || true
        fi
        if which gtk-update-icon-cache >/dev/null 2>&1; then
            gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
        fi
        ;;
esac

exit 0
SH
chmod 755 "${STAGE_DIR}/DEBIAN/postrm"

# Calculate installed size in KiB
INSTALLED_SIZE=$(du -sk "${STAGE_DIR}/usr" | cut -f1)

# 6. DEBIAN/control with upgrade, replaces, and provides fields
cat <<SH > "${STAGE_DIR}/DEBIAN/control"
Package: toth
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_SIZE}
Provides: toth-desktop, toth-cli
Replaces: toth (<< ${VERSION}), toth-desktop, Toth
Breaks: toth-desktop (<< ${VERSION}), Toth (<< ${VERSION})
Maintainer: Toth Maintainers <maintainers@toth.local>
Homepage: https://github.com/toth-rs/toth
Description: Local-first academic reference manager
 Toth is a fast, local-first academic reference manager with deterministic
 multi-format document extraction, SQLite/FTS5 full-text search, automated
 metadata enrichment across 7 academic providers, citation and BibTeX/RIS/CSL
 export, embedded Svelte Web UI, and Stdio MCP 2.0 integration.
SH

# 7. Build the .deb archive
mkdir -p "${DIST_DIR}"
echo "[INFO] Packaging with dpkg-deb..."
dpkg-deb --build --root-owner-group "${STAGE_DIR}" "${DIST_DIR}/${DEB_NAME}"

echo "=========================================="
echo "✅ Debian package generated successfully:"
echo "   ${DIST_DIR}/${DEB_NAME}"
echo "=========================================="
