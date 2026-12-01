#!/usr/bin/env bash
set -euo pipefail

# Builds `dist/ios/RavzCoreFFI.xcframework` containing `ios-arm64` device and
# `ios-arm64_x86_64-simulator` universal static libraries + Clang modulemap (`Phase 4 §14.3`, `§17.1`).

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

ALLOW_SKIP=0
if [[ "${1:-}" == "--allow-skip-unsupported-host" ]]; then
  ALLOW_SKIP=1
fi

OUT_DIR="$ROOT_DIR/dist/ios"
mkdir -p "$OUT_DIR"

if [[ "$(uname -s)" != "Darwin" ]] || ! command -v xcodebuild >/dev/null 2>&1; then
  if [[ "$ALLOW_SKIP" -eq 1 ]]; then
    cat > "$OUT_DIR/SKIPPED_UNSUPPORTED_HOST.json" <<EOF
{
  "artifact": "dist/ios/RavzCoreFFI.xcframework",
  "status": "not_built_in_this_environment",
  "reason": "Host OS is $(uname -s) without Apple Xcode / xcodebuild SDKs (§21.4, §25.3)."
}
EOF
    echo "[build-xcframework] SKIPPED on $(uname -s) (wrote $OUT_DIR/SKIPPED_UNSUPPORTED_HOST.json)"
    exit 0
  fi
  echo "ERROR: Apple Xcode (xcodebuild + lipo) on macOS is required to build RavzCoreFFI.xcframework." >&2
  exit 1
fi

REMAP_FLAGS="--remap-path-prefix=${ROOT_DIR}=/ravz-sdk"
for target in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
  RUSTFLAGS="${RUSTFLAGS:-} ${REMAP_FLAGS}" cargo build --release -p ravz-uniffi --target "$target"
done

STAGE="$ROOT_DIR/target/xcframework-stage"
rm -rf "$STAGE" "$OUT_DIR/RavzCoreFFI.xcframework"
mkdir -p "$STAGE/sim" "$STAGE/headers"

cp "$ROOT_DIR/bindings/uniffi/include/ravz_uniffi.h" "$STAGE/headers/ravz_uniffi.h"
cat > "$STAGE/headers/module.modulemap" <<'EOF'
module RavzCoreFFI {
    header "ravz_uniffi.h"
    export *
}
EOF

lipo -create \
  "$ROOT_DIR/target/aarch64-apple-ios-sim/release/libravz_uniffi.a" \
  "$ROOT_DIR/target/x86_64-apple-ios/release/libravz_uniffi.a" \
  -output "$STAGE/sim/libravz_uniffi.a"

xcodebuild -create-xcframework \
  -library "$ROOT_DIR/target/aarch64-apple-ios/release/libravz_uniffi.a" \
  -headers "$STAGE/headers" \
  -library "$STAGE/sim/libravz_uniffi.a" \
  -headers "$STAGE/headers" \
  -output "$OUT_DIR/RavzCoreFFI.xcframework"

echo "[build-xcframework] OK — built $OUT_DIR/RavzCoreFFI.xcframework"
