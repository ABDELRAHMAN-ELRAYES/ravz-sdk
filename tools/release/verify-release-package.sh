#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

echo "[release-check] Verifying ABI, semver, header, and self-contained RN + Web packaging metadata..."

if ! cmp -s bindings/ffi/include/ravz_ffi.h packages/react-native/cpp/include/ravz_ffi.h; then
  echo "ERROR (REL-002): packages/react-native/cpp/include/ravz_ffi.h is out of sync with bindings/ffi/include/ravz_ffi.h" >&2
  exit 1
fi

if [[ -f packages/react/wasm/ravz_ffi.wasm && -f target/wasm/ravz_ffi.wasm ]]; then
  if ! cmp -s target/wasm/ravz_ffi.wasm packages/react/wasm/ravz_ffi.wasm; then
    echo "ERROR (REL-002): packages/react/wasm/ravz_ffi.wasm is out of sync with target/wasm/ravz_ffi.wasm" >&2
    exit 1
  fi
fi

if [[ -f packages/wasm/wasm/ravz_wasm.wasm && -f target/wasm/ravz_wasm.wasm ]]; then
  if ! cmp -s target/wasm/ravz_wasm.wasm packages/wasm/wasm/ravz_wasm.wasm; then
    echo "ERROR (REL-002): packages/wasm/wasm/ravz_wasm.wasm is out of sync with target/wasm/ravz_wasm.wasm" >&2
    exit 1
  fi
fi

node -e '
  const fs = require("fs");
  const versions = JSON.parse(fs.readFileSync("contracts/versions.json", "utf8"));
  for (const pkgPath of [
    "packages/react-native/package.json",
    "packages/web/package.json",
    "packages/react/package.json",
  ]) {
    const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
    const compat = pkg.ravzCompatibility || {};
    for (const key of ["ffiAbiVersion", "extensionAbiVersion", "publicApiVersion", "documentSchemaVersion"]) {
      if (compat[key] !== versions[key]) {
        console.error(`ERROR (REL-002): ${pkgPath} ravzCompatibility.${key}=${compat[key]} != contracts/versions.json ${versions[key]}`);
        process.exit(1);
      }
    }
  }
  const rnPkg = JSON.parse(fs.readFileSync("packages/react-native/package.json", "utf8"));
  const podspec = fs.readFileSync("packages/react-native/RavzSdk.podspec", "utf8");
  const cmake = fs.readFileSync("packages/react-native/android/CMakeLists.txt", "utf8");
  const bridgeRn = fs.readFileSync("packages/react-native/src/bridge/NativeBridge.ts", "utf8");
  const coreEditor = fs.readFileSync("packages/core/src/editor.ts", "utf8");
  const reactEntry = fs.readFileSync("packages/react/src/index.ts", "utf8").trimStart();

  if (!podspec.includes(`"${rnPkg.version}"`)) {
    console.error(`ERROR (REL-002): RavzSdk.podspec version mismatch vs package.json ${rnPkg.version}`);
    process.exit(1);
  }
  if (podspec.includes("../../")) {
    console.error("ERROR (REL-003): RavzSdk.podspec contains unsafe monorepo ../../ traversal!");
    process.exit(1);
  }
  if (!cmake.includes("RAVZ_PKG_INCLUDE")) {
    console.error("ERROR (REL-003): CMakeLists.txt missing self-contained package include resolution");
    process.exit(1);
  }
  if (!bridgeRn.includes("FFI-ABI-MISMATCH")) {
    console.error("ERROR (REL-002): NativeBridge.ts missing FFI-ABI-MISMATCH guard");
    process.exit(1);
  }
  if (!coreEditor.includes("CONTRACT_BUILD_HASH") || !coreEditor.includes("PROTOCOL_VERSION")) {
    console.error("ERROR (REL-002): packages/core/src/editor.ts missing protocol/contract build hash negotiation guard");
    process.exit(1);
  }
  if (!reactEntry.startsWith("\"use client\";") && !reactEntry.startsWith("\x27use client\x27;")) {
    console.error("ERROR (REL-003): packages/react/src/index.ts missing \"use client\" directive");
    process.exit(1);
  }
'

echo "[release-check] OK — ABI compatibility, podspec/pkg versions, header/WASM parity, and protocol guards verified."
