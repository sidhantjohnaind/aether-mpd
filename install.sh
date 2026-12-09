#!/usr/bin/env bash
set -euo pipefail

REPO="sidhantjohnaind/aether-mpd"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"

echo "==> Installing Aether MPD..."

ARCH="$(uname -m)"
if [ "$ARCH" != "x86_64" ]; then
    echo "Prebuilt binary targets x86_64 (detected: $ARCH). Building from source instead:"
    echo "  git clone https://github.com/${REPO}.git && cd aether-mpd && ./build_linux.sh --install"
    exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

BIN_URL="https://github.com/${REPO}/releases/latest/download/mpd-controller-linux-x86_64"
ICON_URL="https://raw.githubusercontent.com/${REPO}/main/app_icon.png"

if command -v curl >/dev/null 2>&1; then
    curl -fL --progress-bar "$BIN_URL" -o "${BIN_DIR}/aether-mpd"
    curl -fsSL "$ICON_URL" -o "${ICON_DIR}/aether-mpd.png"
elif command -v wget >/dev/null 2>&1; then
    wget -q --show-progress "$BIN_URL" -O "${BIN_DIR}/aether-mpd"
    wget -q "$ICON_URL" -O "${ICON_DIR}/aether-mpd.png"
else
    echo "Error: curl or wget is required."
    exit 1
fi

chmod +x "${BIN_DIR}/aether-mpd"

cat > "${APP_DIR}/aether-mpd.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Aether MPD
Comment=Modern Bit-Perfect MPD Desktop Controller
Exec=${BIN_DIR}/aether-mpd
Icon=aether-mpd
Terminal=false
Categories=AudioVideo;Audio;Player;
Keywords=MPD;Music;Player;Audio;
StartupWMClass=mpd-controller
EOF
chmod +x "${APP_DIR}/aether-mpd.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

if command -v ldconfig >/dev/null 2>&1; then
    MISSING=""
    ldconfig -p 2>/dev/null | grep -q "libX11.so.6" || MISSING="$MISSING libx11-6"
    ldconfig -p 2>/dev/null | grep -q "libxkbcommon.so.0" || MISSING="$MISSING libxkbcommon0"
    ldconfig -p 2>/dev/null | grep -q "libGL.so.1" || MISSING="$MISSING libgl1"
    if [ -n "$MISSING" ]; then
        echo ""
        echo "Note: Missing runtime shared libraries detected. On Ubuntu/Debian run:"
        echo "  sudo apt install -y$MISSING libwayland-client0"
    fi
fi

echo ""
echo "==> Installed to ${BIN_DIR}/aether-mpd"
echo "==> Desktop entry added to ${APP_DIR}/aether-mpd.desktop"
case ":${PATH}:" in
    *":${BIN_DIR}:"*) echo "Run 'aether-mpd' or launch 'Aether MPD' from your app menu." ;;
    *) echo "Add ~/.local/bin to your PATH or run: ${BIN_DIR}/aether-mpd" ;;
esac
