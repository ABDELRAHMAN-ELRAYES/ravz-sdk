#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

if [[ "${1:-}" == "--check-env" ]]; then
  if [[ "$(uname -s)" == "Darwin" ]] && command -v xcodebuild >/dev/null 2>&1; then
    echo "[build-ios] macOS + xcodebuild detected"
    exit 0
  fi
  echo "[build-ios] SKIP: macOS/Xcode not available on this host."
  exit 0
fi

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "ERROR: iOS static library and XCFramework builds require macOS with Xcode installed." >&2
  exit 1
fi

for target in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
  echo "[build-ios] Building ravz-ffi for $target..."
  RUSTFLAGS="--remap-path-prefix=${ROOT_DIR}=/ravz-sdk" cargo build -p ravz-ffi --release --target "$target"
done

mkdir -p platforms/react-native/prebuilt/ios target/ios target/symbols/ios
cp target/aarch64-apple-ios/release/libravz_ffi.a target/symbols/ios/libravz_ffi_device.a.debug
lipo -create \
  target/aarch64-apple-ios-sim/release/libravz_ffi.a \
  target/x86_64-apple-ios/release/libravz_ffi.a \
  -output target/ios/libravz_ffi_sim.a

strip -S target/aarch64-apple-ios/release/libravz_ffi.a || true
strip -S target/ios/libravz_ffi_sim.a || true

rm -rf platforms/react-native/prebuilt/ios/RavzFfi.xcframework
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libravz_ffi.a -headers bindings/ffi/include \
  -library target/ios/libravz_ffi_sim.a -headers bindings/ffi/include \
  -output platforms/react-native/prebuilt/ios/RavzFfi.xcframework

echo "[build-ios] OK — stripped RavzFfi.xcframework staged under platforms/react-native/prebuilt/ios/."
