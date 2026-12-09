#!/usr/bin/env bash
set -euo pipefail

# Build & optional user-local install script for Ubuntu / Debian / Fedora / Arch Linux
cd "$(dirname "$0")"

echo "==> Checking Rust toolchain..."
if ! command -v cargo >/dev/null 2>&1; then
    echo "Error: cargo not found. Install Rust via https://rustup.rs"
    exit 1
fi

echo "==> Note: Runtime shared libraries needed on X11/Wayland Linux:"
echo "    Ubuntu/Debian: sudo apt install -y libx11-6 libxkbcommon0 libwayland-client0 libgl1"
echo ""

echo "==> Building release binary (aether / mpd-controller)..."
cargo build --release

BIN="target/release/mpd-controller"
if [ ! -f "$BIN" ] && [ -n "${CARGO_TARGET_DIR:-}" ]; then
    BIN="${CARGO_TARGET_DIR}/release/mpd-controller"
fi

echo "==> Built: $BIN"

if [ "${1:-}" = "--install" ]; then
    INSTALL_BIN_DIR="${HOME}/.local/bin"
    INSTALL_APP_DIR="${HOME}/.local/share/applications"
    INSTALL_ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"

    mkdir -p "$INSTALL_BIN_DIR" "$INSTALL_APP_DIR" "$INSTALL_ICON_DIR"
    cp "$BIN" "${INSTALL_BIN_DIR}/aether-mpd"
    chmod +x "${INSTALL_BIN_DIR}/aether-mpd"

    cp "app_icon.png" "${INSTALL_ICON_DIR}/aether-mpd.png"
    sed "s|^Exec=.*|Exec=${INSTALL_BIN_DIR}/aether-mpd|" aether.desktop > "${INSTALL_APP_DIR}/aether-mpd.desktop"
    chmod +x "${INSTALL_APP_DIR}/aether-mpd.desktop"

    echo "==> Installed binary to ${INSTALL_BIN_DIR}/aether-mpd"
    echo "==> Installed desktop launcher to ${INSTALL_APP_DIR}/aether-mpd.desktop"
fi
