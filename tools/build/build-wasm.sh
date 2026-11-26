#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

SYSROOT="$ROOT_DIR/.cache/rust-wasm-sysroot"
RUSTC_SYSROOT="$(rustc --print sysroot)"
if [[ -d "${RUSTC_SYSROOT}/lib/rustlib/wasm32-unknown-unknown" ]] || [[ -d "/usr/lib/rustlib/wasm32-unknown-unknown" ]]; then
  EXTRA_RUSTFLAGS=""
elif [[ -d "$SYSROOT/lib/rustlib/wasm32-unknown-unknown" ]]; then
  EXTRA_RUSTFLAGS="--sysroot=${SYSROOT}"
else
  echo "ERROR: wasm32-unknown-unknown Rust stdlib target not found in ${RUSTC_SYSROOT}/lib/rustlib, /usr/lib/rustlib, or $SYSROOT." >&2
  exit 1
fi

LINKER_FLAG=""
if [[ -x "/usr/bin/rust-lld" ]]; then
  LINKER_FLAG="-C linker=/usr/bin/rust-lld"
fi

echo "[build-wasm] Compiling ravz-ffi to wasm32-unknown-unknown (pure std, zero external crates)..."
RUSTFLAGS="${RUSTFLAGS:-} ${EXTRA_RUSTFLAGS} ${LINKER_FLAG} --remap-path-prefix=${ROOT_DIR}=/ravz-sdk" \
  cargo build --target wasm32-unknown-unknown -p ravz-ffi --release

WASM_SRC="$ROOT_DIR/target/wasm32-unknown-unknown/release/ravz_ffi.wasm"
mkdir -p "$ROOT_DIR/target/wasm" "$ROOT_DIR/packages/react/wasm"
cp "$WASM_SRC" "$ROOT_DIR/target/wasm/ravz_ffi.wasm"
cp "$WASM_SRC" "$ROOT_DIR/packages/react/wasm/ravz_ffi.wasm"

WASM_BYTES="$(wc -c < "$ROOT_DIR/target/wasm/ravz_ffi.wasm" | tr -d '[:space:]')"
echo "[build-wasm] OK — built target/wasm/ravz_ffi.wasm (${WASM_BYTES} bytes)"
