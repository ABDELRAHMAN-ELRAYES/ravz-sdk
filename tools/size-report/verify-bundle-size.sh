#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

MAX_STRIPPED_SO_BYTES=$((1572864)) # 1.5 MiB per ABI (`REL-001`)
MAX_HOST_TGZ_BYTES=$((524288))      # 512 KiB host JS + d.ts + C++ + header tarball
MAX_FULL_TGZ_BYTES=$((6291456))     # 6.0 MiB with Android ABIs + iOS XCFramework staged

HOST_SO="target/host-stripped/libravz_ffi.so"
if [[ ! -f "$HOST_SO" ]]; then
  echo "ERROR: Missing stripped host release shared library at $HOST_SO (run ./tools/build/build-host.sh first)." >&2
  exit 1
fi

HOST_SO_BYTES="$(wc -c < "$HOST_SO" | tr -d '[:space:]')"
echo "[bundle-size] Host stripped libravz_ffi.so: ${HOST_SO_BYTES} bytes (limit ${MAX_STRIPPED_SO_BYTES})"
if (( HOST_SO_BYTES > MAX_STRIPPED_SO_BYTES )); then
  echo "ERROR (REL-001): Stripped host libravz_ffi.so (${HOST_SO_BYTES} B) exceeds ${MAX_STRIPPED_SO_BYTES} B" >&2
  exit 1
fi

if command -v strings >/dev/null 2>&1; then
  LEAKED_PATHS="$(strings "$HOST_SO" | grep -F "$ROOT_DIR" || true)"
  if [[ -n "$LEAKED_PATHS" ]]; then
    echo "ERROR (REL-001): Stripped release binary contains unmapped workstation paths ($ROOT_DIR)!" >&2
    exit 1
  fi
fi

# Check any staged Android prebuilt shared libraries if present.
if [[ -d packages/react-native/prebuilt/android ]]; then
  while IFS= read -r so_file; do
    sz="$(wc -c < "$so_file" | tr -d '[:space:]')"
    echo "[bundle-size] $so_file: ${sz} bytes (limit ${MAX_STRIPPED_SO_BYTES})"
    if (( sz > MAX_STRIPPED_SO_BYTES )); then
      echo "ERROR (REL-001): $so_file (${sz} B) exceeds ${MAX_STRIPPED_SO_BYTES} B" >&2
      exit 1
    fi
  done < <(find packages/react-native/prebuilt/android -name "*.so" | sort)
fi

# Check packed npm tarballs if staged under target/release-pkg/.
RN_TARBALL="$(find target/release-pkg -maxdepth 1 -name 'ravz-react-native-*.tgz' 2>/dev/null | head -n 1 || true)"
if [[ -n "$RN_TARBALL" ]]; then
  TGZ_BYTES="$(wc -c < "$RN_TARBALL" | tr -d '[:space:]')"
  LIMIT="$MAX_HOST_TGZ_BYTES"
  if [[ -d packages/react-native/prebuilt/android || -d packages/react-native/prebuilt/ios/RavzFfi.xcframework ]]; then
    LIMIT="$MAX_FULL_TGZ_BYTES"
  fi
  echo "[bundle-size] Packed RN tarball $RN_TARBALL: ${TGZ_BYTES} bytes (limit ${LIMIT})"
  if (( TGZ_BYTES > LIMIT )); then
    echo "ERROR (REL-001): RN Tarball (${TGZ_BYTES} B) exceeds limit ${LIMIT} B" >&2
    exit 1
  fi
fi

WEB_WASM="packages/wasm/wasm/ravz_wasm.wasm"
if [[ -f "$WEB_WASM" ]]; then
  WASM_BYTES="$(wc -c < "$WEB_WASM" | tr -d '[:space:]')"
  echo "[bundle-size] WASM engine $WEB_WASM: ${WASM_BYTES} bytes (limit ${MAX_STRIPPED_SO_BYTES})"
  if (( WASM_BYTES > MAX_STRIPPED_SO_BYTES )); then
    echo "ERROR (REL-001): WASM engine (${WASM_BYTES} B) exceeds ${MAX_STRIPPED_SO_BYTES} B" >&2
    exit 1
  fi
fi

for pkg_glob in 'ravz-wasm-*.tgz' 'ravz-core-*.tgz' 'ravz-web-*.tgz' 'ravz-react-*.tgz'; do
  WEB_TARBALL="$(find target/release-pkg -maxdepth 1 -name "$pkg_glob" ! -name 'ravz-react-native-*.tgz' 2>/dev/null | head -n 1 || true)"
  if [[ -n "$WEB_TARBALL" ]]; then
    WEB_TGZ_BYTES="$(wc -c < "$WEB_TARBALL" | tr -d '[:space:]')"
    WEB_LIMIT=$((1572864)) # 1.5 MiB ceiling per tarball
    echo "[bundle-size] Packed Web tarball $WEB_TARBALL: ${WEB_TGZ_BYTES} bytes (limit ${WEB_LIMIT})"
    if (( WEB_TGZ_BYTES > WEB_LIMIT )); then
      echo "ERROR (REL-001): Web Tarball (${WEB_TGZ_BYTES} B) exceeds limit ${WEB_LIMIT} B" >&2
      exit 1
    fi
  fi
done

echo "[bundle-size] OK — stripped native binary and tarball sizes within REL-001 ceilings."
