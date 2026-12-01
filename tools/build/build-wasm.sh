#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

SYSROOT="$ROOT_DIR/.cache/rust-wasm-sysroot"
WASM_TC="$ROOT_DIR/.cache/rust-wasm-toolchain"
RUSTC_ENV=()
if [[ -x "$WASM_TC/bin/rustc" && -d "$WASM_TC/lib/rustlib/wasm32-unknown-unknown" ]]; then
  RUSTC_ENV=("RUSTC=$WASM_TC/bin/rustc")
  EXTRA_RUSTFLAGS=""
else
  RUSTC_SYSROOT="$(rustc --print sysroot)"
  if [[ -d "${RUSTC_SYSROOT}/lib/rustlib/wasm32-unknown-unknown" ]] || [[ -d "/usr/lib/rustlib/wasm32-unknown-unknown" ]]; then
    EXTRA_RUSTFLAGS=""
  elif [[ -d "$SYSROOT/lib/rustlib/wasm32-unknown-unknown" ]]; then
    EXTRA_RUSTFLAGS="--sysroot=${SYSROOT}"
  else
    echo "ERROR: wasm32-unknown-unknown Rust stdlib target not found in ${RUSTC_SYSROOT}/lib/rustlib, /usr/lib/rustlib, or $SYSROOT." >&2
    exit 1
  fi
fi

LINKER_FLAG=""
if [[ -x "/usr/bin/rust-lld" ]]; then
  LINKER_FLAG="-C linker=/usr/bin/rust-lld"
elif ! command -v rust-lld >/dev/null 2>&1 && [[ -x "/usr/bin/wasm-ld" ]]; then
  mkdir -p "$ROOT_DIR/.cache/bin"
  cat > "$ROOT_DIR/.cache/bin/rust-lld" <<'SHIM'
#!/usr/bin/env bash
if [[ "${1:-}" == "-flavor" && "${2:-}" == "wasm" ]]; then
  shift 2
fi
exec /usr/bin/wasm-ld "$@"
SHIM
  chmod +x "$ROOT_DIR/.cache/bin/rust-lld"
  LINKER_FLAG="-C linker=$ROOT_DIR/.cache/bin/rust-lld"
fi

echo "[build-wasm] Compiling ravz-ffi and ravz-wasm to wasm32-unknown-unknown (pure std, zero external crates)..."
env "${RUSTC_ENV[@]}" RUSTFLAGS="${RUSTFLAGS:-} ${EXTRA_RUSTFLAGS} ${LINKER_FLAG} -C opt-level=z -C strip=symbols --remap-path-prefix=${ROOT_DIR}=/ravz-sdk" \
  cargo build --target wasm32-unknown-unknown -p ravz-ffi -p ravz-wasm --release

WASM_SRC="$ROOT_DIR/target/wasm32-unknown-unknown/release/ravz_ffi.wasm"
WASM_P4_SRC="$ROOT_DIR/target/wasm32-unknown-unknown/release/ravz_wasm.wasm"
mkdir -p "$ROOT_DIR/target/wasm" "$ROOT_DIR/packages/react/wasm" "$ROOT_DIR/packages/wasm/wasm"
cp "$WASM_SRC" "$ROOT_DIR/target/wasm/ravz_ffi.wasm"
cp "$WASM_SRC" "$ROOT_DIR/packages/react/wasm/ravz_ffi.wasm"
cp "$WASM_P4_SRC" "$ROOT_DIR/target/wasm/ravz_wasm.wasm"
cp "$WASM_P4_SRC" "$ROOT_DIR/packages/wasm/wasm/ravz_wasm.wasm"

WASM_BYTES="$(wc -c < "$ROOT_DIR/target/wasm/ravz_ffi.wasm" | tr -d '[:space:]')"
WASM_P4_BYTES="$(wc -c < "$ROOT_DIR/target/wasm/ravz_wasm.wasm" | tr -d '[:space:]')"
echo "[build-wasm] OK — built ravz_ffi.wasm (${WASM_BYTES} B) and ravz_wasm.wasm (${WASM_P4_BYTES} B)"
