#!/usr/bin/env bash
set -euo pipefail

# Bit-for-bit reproducibility verifier (`Phase 4 §17.2`, `§24.8`).
# Compiles `ravz-wasm` (wasm32-unknown-unknown) and `ravz-uniffi` (host native cdylib) twice
# from two distinct symlinked source paths and two clean target directories using
# `--remap-path-prefix` and `--build-id=none`, then asserts identical SHA-256 digests.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TMP_BASE="$(mktemp -d)"
trap 'rm -rf "$TMP_BASE"' EXIT

ln -s "$ROOT_DIR" "$TMP_BASE/workspace-alpha"
ln -s "$ROOT_DIR" "$TMP_BASE/workspace-beta"

WASM_TC="$ROOT_DIR/.cache/rust-wasm-toolchain"
RUSTC_ENV=()
if [[ -x "$WASM_TC/bin/rustc" && -d "$WASM_TC/lib/rustlib/wasm32-unknown-unknown" ]]; then
  RUSTC_ENV=("RUSTC=$WASM_TC/bin/rustc")
fi
LINKER_FLAG=""
if [[ -x "/usr/bin/rust-lld" ]]; then
  LINKER_FLAG="-C linker=/usr/bin/rust-lld"
elif [[ -x "$ROOT_DIR/.cache/bin/rust-lld" ]]; then
  LINKER_FLAG="-C linker=$ROOT_DIR/.cache/bin/rust-lld"
fi

build_once() {
  local ws_link="$1"
  local target_dir="$2"
  (
    cd -P "$ws_link" >/dev/null # physical root still exists; pass symlink path via remap
    CARGO_TARGET_DIR="$target_dir" \
      env "${RUSTC_ENV[@]}" \
      RUSTFLAGS="${LINKER_FLAG} -C opt-level=z -C strip=symbols -C codegen-units=1 --remap-path-prefix=${ROOT_DIR}=/ravz-sdk --remap-path-prefix=${ws_link}=/ravz-sdk" \
      cargo build --quiet --release --target wasm32-unknown-unknown -p ravz-wasm

    CARGO_TARGET_DIR="$target_dir" \
      RUSTFLAGS="-C opt-level=z -C codegen-units=1 -Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,--build-id=none --remap-path-prefix=${ROOT_DIR}=/ravz-sdk --remap-path-prefix=${ws_link}=/ravz-sdk" \
      cargo build --quiet --release -p ravz-uniffi
  )
}

echo "[reproducibility] Building clean pass A and clean pass B..."
build_once "$TMP_BASE/workspace-alpha" "$TMP_BASE/target-a"
build_once "$TMP_BASE/workspace-beta"  "$TMP_BASE/target-b"

WASM_SHA_A="$(sha256sum "$TMP_BASE/target-a/wasm32-unknown-unknown/release/ravz_wasm.wasm" | awk '{print $1}')"
WASM_SHA_B="$(sha256sum "$TMP_BASE/target-b/wasm32-unknown-unknown/release/ravz_wasm.wasm" | awk '{print $1}')"

SO_SHA_A="$(sha256sum "$TMP_BASE/target-a/release/libravz_uniffi.so" | awk '{print $1}')"
SO_SHA_B="$(sha256sum "$TMP_BASE/target-b/release/libravz_uniffi.so" | awk '{print $1}')"

echo "[reproducibility] ravz_wasm.wasm  A=$WASM_SHA_A  B=$WASM_SHA_B"
echo "[reproducibility] libravz_uniffi  A=$SO_SHA_A  B=$SO_SHA_B"

if [[ "$WASM_SHA_A" != "$WASM_SHA_B" ]]; then
  echo "ERROR: Non-reproducible WASM output ($WASM_SHA_A != $WASM_SHA_B)" >&2
  exit 1
fi
if [[ "$SO_SHA_A" != "$SO_SHA_B" ]]; then
  echo "ERROR: Non-reproducible native shared library output ($SO_SHA_A != $SO_SHA_B)" >&2
  exit 1
fi

echo "[reproducibility] OK — bit-for-bit identical SHA-256 across clean builds for ravz_wasm.wasm and libravz_uniffi.so."
