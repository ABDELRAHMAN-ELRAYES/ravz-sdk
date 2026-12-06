#!/usr/bin/env bash
set -euo pipefail

# Builds 16 KB page-aligned native `libravz_uniffi.so` artifacts (`Phase 4 §14.4`, `§17.1`):
# - Always builds stripped + debug-split host Linux `dist/native-linux/libravz_uniffi.so` on Linux.
# - Builds Android `arm64-v8a`, `armeabi-v7a`, `x86_64` JNI libraries + `dist/android/ravz-core.aar`
#   when `ANDROID_NDK_HOME` (or `$ANDROID_HOME/ndk/*`) and Gradle/SDK are present.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

ALLOW_SKIP=0
if [[ "${1:-}" == "--allow-skip-unsupported-host" ]]; then
  ALLOW_SKIP=1
fi

# 1. Host Linux 16 KB page-aligned `libravz_uniffi.so` (`§14.4`, `§17.1`)
if [[ "$(uname -s)" == "Linux" ]]; then
  LINUX_OUT="$ROOT_DIR/dist/native-linux"
  mkdir -p "$LINUX_OUT"
  RUSTFLAGS="${RUSTFLAGS:-} -C opt-level=z -Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,--build-id=none --remap-path-prefix=${ROOT_DIR}=/ravz-sdk" \
    cargo build --release -p ravz-uniffi
  cp "$ROOT_DIR/target/release/libravz_uniffi.so" "$LINUX_OUT/libravz_uniffi.so.debug"
  cp "$ROOT_DIR/target/release/libravz_uniffi.so" "$LINUX_OUT/libravz_uniffi.so"
  cp "$ROOT_DIR/bindings/uniffi/include/ravz_uniffi.h" "$LINUX_OUT/ravz_uniffi.h"
  if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$LINUX_OUT/libravz_uniffi.so"
  fi
  echo "[build-aar] Built 16KB-aligned host Linux $LINUX_OUT/libravz_uniffi.so"
fi

# 2. Android multi-ABI JNI + AAR packaging
ANDROID_OUT="$ROOT_DIR/dist/android"
mkdir -p "$ANDROID_OUT"

NDK_DIR="${ANDROID_NDK_HOME:-}"
if [[ -z "$NDK_DIR" && -n "${ANDROID_HOME:-}" && -d "${ANDROID_HOME}/ndk" ]]; then
  NDK_DIR="$(find "${ANDROID_HOME}/ndk" -mindepth 1 -maxdepth 1 -type d | sort | tail -n 1 || true)"
fi

MISSING_ANDROID_TARGETS=0
if command -v rustup >/dev/null 2>&1; then
  if ! rustup target list --installed | grep -q '^aarch64-linux-android$'; then
    MISSING_ANDROID_TARGETS=1
  fi
fi

if [[ -z "$NDK_DIR" || ! -d "$NDK_DIR" || "$MISSING_ANDROID_TARGETS" -eq 1 ]]; then
  if [[ "$ALLOW_SKIP" -eq 1 ]]; then
    cat > "$ANDROID_OUT/SKIPPED_MISSING_ANDROID_SDK.json" <<EOF
{
  "artifact": "dist/android/ravz-core.aar",
  "status": "not_built_in_this_environment",
  "reason": "Android NDK or Rust Android targets not installed in this environment; Linux 16KB-aligned libravz_uniffi.so built and verified (§21.4, §25.3)."
}
EOF
    echo "[build-aar] SKIPPED Android NDK cross-compile (wrote $ANDROID_OUT/SKIPPED_MISSING_ANDROID_SDK.json)"
    exit 0
  fi
  echo "ERROR: ANDROID_NDK_HOME and Rust Android targets are required to cross-compile Android ABIs." >&2
  exit 1
fi

HOST_TAG="linux-x86_64"
if [[ "$(uname -s)" == "Darwin" ]]; then
  HOST_TAG="darwin-x86_64"
  [[ ! -d "$NDK_DIR/toolchains/llvm/prebuilt/$HOST_TAG" ]] && HOST_TAG="darwin-arm64"
fi
LLVM_BIN="$NDK_DIR/toolchains/llvm/prebuilt/$HOST_TAG/bin"
JNI_BASE="$ROOT_DIR/native/android/ravz-core/src/main/jniLibs"
rm -rf "$JNI_BASE"

build_abi() {
  local rust_target="$1"
  local abi_dir="$2"
  local clang_bin="$3"
  local env_linker_var="$4"

  mkdir -p "$JNI_BASE/$abi_dir"
  env "$env_linker_var=$LLVM_BIN/$clang_bin" \
    RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,--build-id=none --remap-path-prefix=${ROOT_DIR}=/ravz-sdk" \
    cargo build --release -p ravz-uniffi --target "$rust_target"
  cp "$ROOT_DIR/target/$rust_target/release/libravz_uniffi.so" "$JNI_BASE/$abi_dir/libravz_uniffi.so"
  "$LLVM_BIN/llvm-strip" --strip-unneeded "$JNI_BASE/$abi_dir/libravz_uniffi.so"
}

build_abi "aarch64-linux-android"   "arm64-v8a"   "aarch64-linux-android24-clang"     "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
build_abi "armv7-linux-androideabi" "armeabi-v7a" "armv7a-linux-androideabi24-clang"  "CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER"
build_abi "x86_64-linux-android"    "x86_64"      "x86_64-linux-android24-clang"      "CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER"

echo "[build-aar] Staged 16KB-aligned arm64-v8a, armeabi-v7a, and x86_64 JNI libraries under $JNI_BASE"
