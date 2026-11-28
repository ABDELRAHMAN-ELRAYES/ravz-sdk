#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

if [[ "${1:-}" == "--check-env" ]]; then
  if [[ -n "${ANDROID_NDK_HOME:-}" && -d "${ANDROID_NDK_HOME}" ]]; then
    echo "[build-android] ANDROID_NDK_HOME=$ANDROID_NDK_HOME"
    exit 0
  fi
  echo "[build-android] SKIP: ANDROID_NDK_HOME not set on this host."
  exit 0
fi

if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  echo "ERROR: ANDROID_NDK_HOME is unset. Install Android NDK r26+ and export ANDROID_NDK_HOME." >&2
  exit 1
fi

HOST_TAG="$(uname -s | tr '[:upper:]' '[:lower:]')-x86_64"
TOOLCHAIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin"
if [[ ! -d "$TOOLCHAIN" ]]; then
  echo "ERROR: NDK LLVM toolchain directory not found at $TOOLCHAIN" >&2
  exit 1
fi

STRIP_BIN="$TOOLCHAIN/llvm-strip"
mkdir -p target/symbols/android

build_abi() {
  local rust_target="$1"
  local abi="$2"
  local cc_prefix="$3"
  local clang_cc="$TOOLCHAIN/${cc_prefix}24-clang"
  local ar_bin="$TOOLCHAIN/llvm-ar"

  if [[ ! -x "$clang_cc" ]]; then
    echo "ERROR: NDK compiler not found or not executable at $clang_cc" >&2
    exit 1
  fi

  echo "[build-android] Building ravz-ffi (cdylib + staticlib) for $rust_target ($abi)..."
  env \
    "RUSTFLAGS=--remap-path-prefix=${ROOT_DIR}=/ravz-sdk" \
    "CC_${rust_target//-/_}=$clang_cc" \
    "AR_${rust_target//-/_}=$ar_bin" \
    "CARGO_TARGET_$(echo "$rust_target" | tr '[:lower:]-' '[:upper:]_')_LINKER=$clang_cc" \
    cargo build -p ravz-ffi --release --target "$rust_target"

  mkdir -p "target/android/$abi/release" "target/symbols/android/$abi" "packages/react-native/prebuilt/android/$abi"
  cp "target/$rust_target/release/libravz_ffi.a" "target/android/$abi/release/libravz_ffi.a"
  cp "target/$rust_target/release/libravz_ffi.so" "target/symbols/android/$abi/libravz_ffi.so.debug"

  cp "target/$rust_target/release/libravz_ffi.so" "packages/react-native/prebuilt/android/$abi/libravz_ffi.so"
  if [[ -x "$STRIP_BIN" ]]; then
    "$STRIP_BIN" --strip-unneeded "packages/react-native/prebuilt/android/$abi/libravz_ffi.so"
  fi
}

build_abi "aarch64-linux-android" "arm64-v8a" "aarch64-linux-android"
build_abi "armv7-linux-androideabi" "armeabi-v7a" "armv7a-linux-androideabi"
build_abi "x86_64-linux-android" "x86_64" "x86_64-linux-android"

echo "[build-android] OK — stripped Android .so ABIs staged under packages/react-native/prebuilt/android/<abi>/."
