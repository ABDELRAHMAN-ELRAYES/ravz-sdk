#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

OUT_DIR="$ROOT_DIR/target/release-pkg"
mkdir -p "$OUT_DIR"

# 1. Rebuild pure-std wasm32-unknown-unknown binaries & compile TypeScript ESM + .d.ts outputs.
"$ROOT_DIR/tools/build/build-wasm.sh"
"$ROOT_DIR/tools/build/build-web-packages.sh"

# 2. Pack `@ravz/wasm`, `@ravz/core`, `@ravz/web`, and `@ravz/react` tarballs deterministically.
find "$OUT_DIR" -maxdepth 1 \( -name 'ravz-wasm-*.tgz' -o -name 'ravz-core-*.tgz' -o -name 'ravz-web-*.tgz' -o -name 'ravz-react-*.tgz' \) ! -name 'ravz-react-native-*.tgz' -delete

for pkg in wasm core web react; do
  TARBALL_NAME="$(cd "$ROOT_DIR/packages/$pkg" && npm pack --silent --pack-destination "$OUT_DIR")"
  echo "[pack-web] Packed $pkg -> $OUT_DIR/$TARBALL_NAME ($(wc -c < "$OUT_DIR/$TARBALL_NAME") bytes)"
done

# 3. Update SHA256SUMS + web SBOM documenting zero external runtime deps & zero-import WASM.
(cd "$OUT_DIR" && ls -1 *.tgz | sort | xargs sha256sum > SHA256SUMS)
node -e '
  const fs = require("fs");
  const versions = JSON.parse(fs.readFileSync("contracts/versions.json", "utf8"));
  const wasmBytes = fs.statSync("packages/wasm/wasm/ravz_wasm.wasm").size;
  const packages = ["wasm", "core", "web", "react"].map((dir) => {
    const pkg = JSON.parse(fs.readFileSync(`packages/${dir}/package.json`, "utf8"));
    return {
      name: pkg.name,
      version: pkg.version,
      license: pkg.license,
      dependencies: pkg.dependencies || {},
      peerDependencies: pkg.peerDependencies || {},
    };
  });
  const sbom = {
    bomFormat: "CycloneDX-minimal",
    specVersion: "1.5",
    components: packages,
    compatibility: versions,
    wasmEngineBytes: wasmBytes,
    wasmHostImports: [],
    rustCoreExternalCrates: [],
  };
  fs.writeFileSync(process.argv[1], JSON.stringify(sbom, null, 2) + "\n");
' "$OUT_DIR/sbom-web.json"

echo "[pack-web] OK — packed @ravz/{wasm,core,web,react} + SHA256SUMS + sbom-web.json"
