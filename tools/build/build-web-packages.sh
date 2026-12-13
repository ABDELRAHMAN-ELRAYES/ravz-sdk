#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

if command -v tsc >/dev/null 2>&1; then
  TSC_BIN="tsc"
elif [[ -x "$HOME/.local/share/pnpm/tsc" ]]; then
  TSC_BIN="$HOME/.local/share/pnpm/tsc"
else
  echo "ERROR: tsc not found." >&2
  exit 1
fi

for pkg in tokens icons wasm core web react react-kit testing; do
  pkg_dir="$ROOT_DIR/packages/$pkg"
  if [[ ! -f "$pkg_dir/tsconfig.build.json" ]]; then
    continue
  fi
  mkdir -p "$pkg_dir/dist"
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

# Copy generated stylesheets to dist/ for CSS subpath exports
if [[ -f "$ROOT_DIR/packages/tokens/src/tokens.css" ]]; then
  cp "$ROOT_DIR/packages/tokens/src/tokens.css" "$ROOT_DIR/packages/tokens/dist/tokens.css"
fi
if [[ -f "$ROOT_DIR/packages/react-kit/src/styles/ravz.css" ]]; then
  cp "$ROOT_DIR/packages/react-kit/src/styles/ravz.css" "$ROOT_DIR/packages/react-kit/dist/styles.css"
fi

# Post-build verification: preserve "use client" directive in @ravz/react & @ravz/react-kit client modules & zero test-hook leakage in "."
if [[ -f "$ROOT_DIR/packages/react-kit/dist/index.js" ]]; then
  node -e '
    const fs = require("fs");
    const kitEntry = fs.readFileSync(process.argv[1], "utf8").trimStart();
    if (!kitEntry.startsWith("\"use client\";") && !kitEntry.startsWith("\x27use client\x27;")) {
      console.error("ERROR: packages/react-kit/dist/index.js missing top-level \"use client\" directive!");
      process.exit(1);
    }
  ' "$ROOT_DIR/packages/react-kit/dist/index.js"
fi
if [[ -f "$ROOT_DIR/packages/react/dist/index.js" ]]; then
  node -e '
    const fs = require("fs");
    const reactEntry = fs.readFileSync(process.argv[1], "utf8").trimStart();
    if (!reactEntry.startsWith("\"use client\";") && !reactEntry.startsWith("\x27use client\x27;")) {
      console.error("ERROR: packages/react/dist/index.js missing top-level \"use client\" directive!");
      process.exit(1);
    }
    const webEntry = fs.readFileSync(process.argv[2], "utf8");
    for (const forbidden of ["./testing", "createResourceLedger", "assertSurfaceDomConsistent"]) {
      if (reactEntry.includes(forbidden) || webEntry.includes(forbidden)) {
        console.error("ERROR: Production index.js leaks testing symbol:", forbidden);
        process.exit(1);
      }
    }
  ' "$ROOT_DIR/packages/react/dist/index.js" "$ROOT_DIR/packages/web/dist/index.js"
fi

echo "[build-web-packages] OK — compiled @ravz/{wasm,core,web,react,testing} ESM + declarations and verified 'use client' & testing isolation."
