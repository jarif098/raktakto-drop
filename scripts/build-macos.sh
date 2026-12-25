#!/usr/bin/env bash
set -euo pipefail
# Build Raktakto Drop for macOS (Desktop Tauri v2 + CLI Daemon + optional iOS XCFramework)

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT/apps/desktop"
npm install
npm run build

cd "$REPO_ROOT"
cargo build --release -p raktakto-drop-desktop -p raktakto-cli
echo "macOS binaries built:"
echo "  Desktop GUI: $REPO_ROOT/target/release/raktakto-drop-desktop"
echo "  CLI Daemon:  $REPO_ROOT/target/release/raktakto-cli"
echo "To build the iOS XCFramework: ./apps/ios/build-ios-xcframework.sh"
