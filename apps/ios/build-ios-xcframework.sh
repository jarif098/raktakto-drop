#!/usr/bin/env bash
set -euo pipefail

# Build RaktaktoFFI.xcframework from crates/raktakto-ffi for iOS devices + simulator (run on macOS with Xcode).
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
OUT_DIR="$SCRIPT_DIR/Frameworks"

cd "$REPO_ROOT"
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios

echo "=== Building raktakto-ffi for aarch64-apple-ios (device) ==="
cargo build --release -p raktakto-ffi --target aarch64-apple-ios

echo "=== Building raktakto-ffi for iOS Simulator (arm64 + x86_64) ==="
cargo build --release -p raktakto-ffi --target aarch64-apple-ios-sim
cargo build --release -p raktakto-ffi --target x86_64-apple-ios

SIM_FAT="$REPO_ROOT/target/ios-sim-fat"
mkdir -p "$SIM_FAT" "$OUT_DIR"
lipo -create \
  "$REPO_ROOT/target/aarch64-apple-ios-sim/release/libraktakto_ffi.a" \
  "$REPO_ROOT/target/x86_64-apple-ios/release/libraktakto_ffi.a" \
  -output "$SIM_FAT/libraktakto_ffi.a"

rm -rf "$OUT_DIR/RaktaktoFFI.xcframework"
xcodebuild -create-xcframework \
  -library "$REPO_ROOT/target/aarch64-apple-ios/release/libraktakto_ffi.a" \
  -headers "$REPO_ROOT/crates/raktakto-ffi/include" \
  -library "$SIM_FAT/libraktakto_ffi.a" \
  -headers "$REPO_ROOT/crates/raktakto-ffi/include" \
  -output "$OUT_DIR/RaktaktoFFI.xcframework"

echo "=== Built $OUT_DIR/RaktaktoFFI.xcframework ==="
echo "Generate Xcode project with: cd apps/ios && xcodegen generate"
