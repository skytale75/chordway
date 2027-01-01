#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"

echo "Building chordway (release)..."
cargo build --release --manifest-path "${SCRIPT_DIR}/Cargo.toml"

mkdir -p "${BIN_DIR}"
install -m 755 "${SCRIPT_DIR}/target/release/chordway" "${BIN_DIR}/chordway"
echo "Installed binary to ${BIN_DIR}/chordway"

if [[ -f "${SCRIPT_DIR}/assets/dev.chordway.editor.desktop" ]]; then
    mkdir -p "${APP_DIR}"
    install -m 644 "${SCRIPT_DIR}/assets/dev.chordway.editor.desktop" "${APP_DIR}/dev.chordway.editor.desktop"
fi

if [[ -f "${SCRIPT_DIR}/assets/chordway.png" ]]; then
    mkdir -p "${ICON_DIR}"
    install -m 644 "${SCRIPT_DIR}/assets/chordway.png" "${ICON_DIR}/chordway.png"
fi

echo "Initializing ~/.config/chordway/..."
"${BIN_DIR}/chordway" install

echo "Done! Make sure ${BIN_DIR} is in your PATH."
