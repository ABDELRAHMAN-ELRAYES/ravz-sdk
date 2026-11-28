#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

PKG_DIR="$ROOT_DIR/packages/react"
OUT_DIR="$ROOT_DIR/target/release-pkg"
mkdir -p "$OUT_DIR"

# 1. Rebuild pure-std wasm32-unknown-unknown binary cleanly & stage inside packages/react/wasm/.
"$ROOT_DIR/tools/build/build-wasm.sh"

# 2. Clean & compile TypeScript SDK (`src/` -> `dist/*.js` + `dist/*.d.ts`).
rm -rf "$PKG_DIR/dist"
if command -v tsc >/dev/null 2>&1; then
  TSC_BIN="tsc"
elif [[ -x "$HOME/.local/share/pnpm/tsc" ]]; then
  TSC_BIN="$HOME/.local/share/pnpm/tsc"
else
  echo "ERROR: TypeScript compiler (tsc) not found." >&2
  exit 1
fi
"$TSC_BIN" -p "$PKG_DIR/tsconfig.build.json"

# 3. Add explicit `.js` extensions to relative imports/exports inside `dist/` for standard ESM.
node -e '
  const fs = require("fs");
  const path = require("path");
  const distDir = process.argv[1];
  function walk(dir) {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.name.endsWith(".js")) {
        let code = fs.readFileSync(full, "utf8");
        code = code.replace(/(from\s+[\"\x27])(\.\.?\/[^\"\x27]+?)([\"\x27])/g, (m, p1, spec, p3) => {
          if (/\.(js|json|mjs|cjs|wasm)$/.test(spec)) return m;
          const target = path.resolve(path.dirname(full), spec);
          const fixed = fs.existsSync(target) && fs.statSync(target).isDirectory()
            ? `${spec}/index.js`
            : `${spec}.js`;
          return `${p1}${fixed}${p3}`;
        });
        fs.writeFileSync(full, code);
      }
    }
  }
  walk(distDir);
' "$PKG_DIR/dist"

# 4. Pack npm tarball deterministically into target/release-pkg/.
find "$OUT_DIR" -maxdepth 1 -name 'ravz-react-*.tgz' ! -name 'ravz-react-native-*.tgz' -delete
TARBALL_NAME="$(cd "$PKG_DIR" && npm pack --silent --pack-destination "$OUT_DIR")"
TARBALL_PATH="$OUT_DIR/$TARBALL_NAME"

# 5. Update SHA256SUMS + web SBOM documenting zero external runtime deps & zero-import WASM.
(cd "$OUT_DIR" && ls -1 *.tgz | sort | xargs sha256sum > SHA256SUMS)
node -e '
  const fs = require("fs");
  const pkg = JSON.parse(fs.readFileSync("packages/react/package.json", "utf8"));
  const versions = JSON.parse(fs.readFileSync("contracts/versions.json", "utf8"));
  const wasmBytes = fs.statSync("packages/react/wasm/ravz_ffi.wasm").size;
  const sbom = {
    bomFormat: "CycloneDX-minimal",
    specVersion: "1.5",
    component: {
      name: pkg.name,
      version: pkg.version,
      license: pkg.license,
      externalRuntimeDependencies: Object.keys(pkg.dependencies || {}),
      peerDependencies: pkg.peerDependencies,
      compatibility: versions,
      wasmEngineBytes: wasmBytes,
      wasmHostImports: [],
    },
    rustCoreExternalCrates: [],
  };
  fs.writeFileSync(process.argv[1], JSON.stringify(sbom, null, 2) + "\n");
' "$OUT_DIR/sbom-web.json"

echo "[pack-web] OK — packed $TARBALL_PATH ($(wc -c < "$TARBALL_PATH") bytes) + SHA256SUMS + sbom-web.json"
