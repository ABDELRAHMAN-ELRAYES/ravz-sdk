#!/usr/bin/env bash
set -euo pipefail

# Master Phase 4 distribution packager (`§17.1`, `§17.4`).
# Produces `dist/` with:
# - `dist/wasm/` (`ravz_wasm.wasm` + `@ravz/wasm` tarball)
# - `dist/core/` (`@ravz/core` tarball)
# - `dist/native-linux/` (16KB-aligned stripped `libravz_uniffi.so` + debug symbols + `ravz_uniffi.h`)
# - `dist/ios/` (`RavzCoreFFI.xcframework` or honest skip record on non-macOS)
# - `dist/android/` (`ravz-core.aar` or honest skip record when NDK absent)
# - `dist/size-report.json`, `dist/manifest.json`, and `dist/SHA256SUMS`

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

rm -rf "$ROOT_DIR/dist"
mkdir -p "$ROOT_DIR/dist/wasm" "$ROOT_DIR/dist/core"

# 1. Verify single-source codegen is clean (`§16`)
node "$ROOT_DIR/tools/codegen/generate.mjs" --check

# 2. Build WASM (`ravz-wasm`)
"$ROOT_DIR/tools/build/build-wasm.sh"
cp "$ROOT_DIR/packages/wasm/wasm/ravz_wasm.wasm" "$ROOT_DIR/dist/wasm/ravz_wasm.wasm"

# 3. Compile `@ravz/wasm` and `@ravz/core` TypeScript -> standard ESM `.js` + `.d.ts`
if command -v tsc >/dev/null 2>&1; then
  TSC_BIN="tsc"
elif [[ -x "$HOME/.local/share/pnpm/tsc" ]]; then
  TSC_BIN="$HOME/.local/share/pnpm/tsc"
else
  echo "ERROR: tsc not found." >&2
  exit 1
fi

for pkg_dir in "$ROOT_DIR/packages/wasm" "$ROOT_DIR/packages/core"; do
  rm -rf "$pkg_dir/dist"
  "$TSC_BIN" -p "$pkg_dir/tsconfig.build.json"
  node -e '
    const fs = require("fs");
    const path = require("path");
    function fixEsm(dir) {
      for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
        const full = path.join(dir, entry.name);
        if (entry.isDirectory()) fixEsm(full);
        else if (entry.name.endsWith(".js") || entry.name.endsWith(".d.ts")) {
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
    fixEsm(process.argv[1]);
  ' "$pkg_dir/dist"
done

WASM_TGZ="$(cd "$ROOT_DIR/packages/wasm" && npm pack --silent --pack-destination "$ROOT_DIR/dist/wasm")"
CORE_TGZ="$(cd "$ROOT_DIR/packages/core" && npm pack --silent --pack-destination "$ROOT_DIR/dist/core")"

# 4. Build native artifacts (Linux 16KB `.so`, plus XCFramework / AAR when host SDKs are present)
"$ROOT_DIR/tools/build/build-xcframework.sh" --allow-skip-unsupported-host
"$ROOT_DIR/tools/build/build-aar.sh" --allow-skip-unsupported-host

# 5. Workstation path hygiene check (`§17.2`): zero unmapped `$ROOT_DIR` strings in release binaries
if command -v strings >/dev/null 2>&1; then
  for bin_file in "$ROOT_DIR/dist/wasm/ravz_wasm.wasm" "$ROOT_DIR/dist/native-linux/libravz_uniffi.so"; do
    if [[ -f "$bin_file" ]]; then
      LEAKED="$(strings "$bin_file" | grep -F "$ROOT_DIR" || true)"
      if [[ -n "$LEAKED" ]]; then
        echo "ERROR: Unmapped workstation path ($ROOT_DIR) leaked into $bin_file!" >&2
        exit 1
      fi
    fi
  done
fi

# 6. Emit `dist/size-report.json`, `dist/manifest.json`, and `dist/SHA256SUMS` (`§17.1`, `§17.4`)
node -e '
  const crypto = require("crypto");
  const { execSync } = require("child_process");
  const fs = require("fs");
  const path = require("path");
  const zlib = require("zlib");

  const root = process.argv[1];
  const distDir = path.join(root, "dist");

  function walk(dir, out = []) {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, e.name);
      if (e.isDirectory()) walk(full, out);
      else if (!["manifest.json", "size-report.json", "SHA256SUMS"].includes(e.name)) out.push(full);
    }
    return out.sort();
  }

  function metricsFor(absPath) {
    const buf = fs.readFileSync(absPath);
    const sha256 = crypto.createHash("sha256").update(buf).digest("hex");
    const gz = zlib.gzipSync(buf, { level: 9 });
    const br = zlib.brotliCompressSync(buf, {
      params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 },
    });
    return {
      path: path.relative(distDir, absPath),
      sha256,
      rawBytes: buf.length,
      gzipBytes: gz.length,
      brotliBytes: br.length,
    };
  }

  const artifacts = walk(distDir).map(metricsFor);
  const wasmMetric = artifacts.find(a => a.path === "wasm/ravz_wasm.wasm");
  const coreTgzMetric = artifacts.find(a => a.path.startsWith("core/ravz-core-"));
  const soMetric = artifacts.find(a => a.path === "native-linux/libravz_uniffi.so");

  const sizeReport = {
    schemaVersion: 1,
    phase: 4,
    provisionalBudgets: {
      wasmGzipMaxBytes: 358400, // 350 KiB provisional Phase 0 ceiling (ADR-S10)
      nativePerAbiMaxBytes: 1572864, // 1.5 MiB per stripped ABI
    },
    summary: {
      wasmEngine: wasmMetric || null,
      coreTarball: coreTgzMetric || null,
      nativeLinuxStrippedSo: soMetric || null,
    },
  };
  fs.writeFileSync(path.join(distDir, "size-report.json"), JSON.stringify(sizeReport, null, 2) + "\n");

  const rustcVer = execSync("rustc --version", { encoding: "utf8" }).trim();
  const gitRev = execSync("git rev-parse HEAD", { cwd: root, encoding: "utf8" }).trim();
  const versions = JSON.parse(fs.readFileSync(path.join(root, "contracts/versions.json"), "utf8"));

  const manifest = {
    manifestVersion: 1,
    sdkVersion: "0.1.0",
    protocolVersion: versions.protocolVersion,
    contractBuildHash: "ravz-contracts-v1-p4-b100",
    gitRevision: gitRev,
    toolchains: {
      rustc: rustcVer,
      node: process.version,
      hostPlatform: `${process.platform}-${process.arch}`,
    },
    artifacts,
  };
  fs.writeFileSync(path.join(distDir, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");

  const sums = artifacts.map(a => `${a.sha256}  ${a.path}`).join("\n") + "\n";
  fs.writeFileSync(path.join(distDir, "SHA256SUMS"), sums);
' "$ROOT_DIR"

echo "[build-phase4-dist] OK — packed $WASM_TGZ + $CORE_TGZ and wrote dist/manifest.json, dist/size-report.json, dist/SHA256SUMS"
