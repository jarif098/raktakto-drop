#!/usr/bin/env bash
set -euo pipefail
# Build Raktakto Drop for Linux (Desktop Tauri v2 + CLI Daemon)
# Prerequisites (Debian/Ubuntu):
#   sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT/apps/desktop"
npm install
npm run build

cd "$REPO_ROOT"
cargo build --release -p raktakto-drop-desktop -p raktakto-cli
echo "Linux binaries built:"
echo "  Desktop GUI: $REPO_ROOT/target/release/raktakto-drop-desktop"
echo "  CLI Daemon:  $REPO_ROOT/target/release/raktakto-cli"
