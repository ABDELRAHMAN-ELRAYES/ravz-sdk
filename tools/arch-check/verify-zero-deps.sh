#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

echo "[zero-dep-audit] Verifying Cargo workspace has zero external dependencies..."

# Ensure Cargo.lock is synchronized with Cargo.toml without network access.
cargo metadata --format-version 1 --offline > /dev/null

if [[ ! -f Cargo.lock ]]; then
    echo "ERROR: Cargo.lock is missing." >&2
    exit 1
fi

# 1. In Cargo.lock, any external crate (crates.io, git, sparse registry) carries a `source = "..."` line.
if grep -nE '^\s*source\s*=' Cargo.lock; then
    echo "ERROR: External crate source detected in Cargo.lock! Zero external crates are permitted." >&2
    exit 1
fi

# 2. Verify every package in Cargo.lock is an internal workspace `ravz-*` crate.
NON_RAVZ_PKGS="$(awk '
    /^\[\[package\]\]/ { in_pkg=1; next }
    in_pkg && /^name = / {
        gsub(/^name = "|"/, "", $0)
        if ($0 !~ /^ravz-/) { print $0 }
        in_pkg=0
    }
' Cargo.lock)"

if [[ -n "$NON_RAVZ_PKGS" ]]; then
    echo "ERROR: Unauthorized non-workspace package(s) in Cargo.lock:" >&2
    echo "$NON_RAVZ_PKGS" >&2
    exit 1
fi

# 3. Inspect all Cargo.toml files to ensure no external dependency entries exist.
while IFS= read -r toml_file; do
    bad_deps="$(awk '
        /^\[((dev-|build-)?dependencies|workspace\.dependencies)\]/ { in_deps=1; next }
        /^\[/ { in_deps=0; next }
        in_deps && NF > 0 && $1 !~ /^#/ {
            if ($0 !~ /^ravz-[a-z0-9_-]+[[:space:]]*=[[:space:]]*\{[[:space:]]*path[[:space:]]*=/) {
                print FILENAME ":" NR ": " $0
            }
        }
    ' "$toml_file")"
    if [[ -n "$bad_deps" ]]; then
        echo "ERROR: External or non-path dependency found in $toml_file:" >&2
        echo "$bad_deps" >&2
        exit 1
    fi
done < <(find . -maxdepth 4 -name "Cargo.toml" -not -path "./target/*" | sort)

# 4. Verify crates/ravz-doc has zero dependencies of any kind.
DOC_DEPS="$(awk '
    /^\[(dev-|build-)?dependencies\]/ { in_deps=1; next }
    /^\[/ { in_deps=0; next }
    in_deps && NF > 0 && $1 !~ /^#/ { print $0 }
' crates/ravz-doc/Cargo.toml)"
if [[ -n "$DOC_DEPS" ]]; then
    echo "ERROR: crates/ravz-doc/Cargo.toml must have zero dependencies, found:" >&2
    echo "$DOC_DEPS" >&2
    exit 1
fi

# 5. Verify crates/ravz-editor runtime dependencies contain ONLY ravz-doc.
ED_DEPS="$(awk '
    /^\[dependencies\]/ { in_deps=1; next }
    /^\[/ { in_deps=0; next }
    in_deps && NF > 0 && $1 !~ /^#/ { print $1 }
' crates/ravz-editor/Cargo.toml)"
if [[ "$ED_DEPS" != "ravz-doc" ]]; then
    echo "ERROR: crates/ravz-editor [dependencies] must contain exclusively ravz-doc, found: '$ED_DEPS'" >&2
    exit 1
fi

# 5b. Verify crates/ravz-render runtime dependencies contain ONLY ravz-doc and ravz-editor.
REN_DEPS="$(awk '
    /^\[dependencies\]/ { in_deps=1; next }
    /^\[/ { in_deps=0; next }
    in_deps && NF > 0 && $1 !~ /^#/ { print $1 }
' crates/ravz-render/Cargo.toml | sort)"
EXPECTED_REN_DEPS=$'ravz-doc\nravz-editor'
if [[ "$REN_DEPS" != "$EXPECTED_REN_DEPS" ]]; then
    echo "ERROR: crates/ravz-render [dependencies] must contain exclusively ravz-doc and ravz-editor, found: '$REN_DEPS'" >&2
    exit 1
fi

# 5c. Verify crates/ravz-extension runtime dependencies contain ONLY ravz-doc, ravz-editor, and ravz-render.
EXT_DEPS="$(awk '
    /^\[dependencies\]/ { in_deps=1; next }
    /^\[/ { in_deps=0; next }
    in_deps && NF > 0 && $1 !~ /^#/ { print $1 }
' crates/ravz-extension/Cargo.toml | sort)"
EXPECTED_EXT_DEPS=$'ravz-doc\nravz-editor\nravz-render'
if [[ "$EXT_DEPS" != "$EXPECTED_EXT_DEPS" ]]; then
    echo "ERROR: crates/ravz-extension [dependencies] must contain exclusively ravz-doc, ravz-editor, and ravz-render, found: '$EXT_DEPS'" >&2
    exit 1
fi

# 5d. Verify crates/ravz-api runtime dependencies contain ONLY ravz-doc, ravz-editor, ravz-render, and (optionally) ravz-extension.
API_DEPS="$(awk '
    /^\[dependencies\]/ { in_deps=1; next }
    /^\[/ { in_deps=0; next }
    in_deps && NF > 0 && $1 !~ /^#/ { print $1 }
' crates/ravz-api/Cargo.toml | sort)"
EXPECTED_API_DEPS_4=$'ravz-doc\nravz-editor\nravz-render'
EXPECTED_API_DEPS_5=$'ravz-doc\nravz-editor\nravz-extension\nravz-render'
if [[ "$API_DEPS" != "$EXPECTED_API_DEPS_4" && "$API_DEPS" != "$EXPECTED_API_DEPS_5" ]]; then
    echo "ERROR: crates/ravz-api [dependencies] must contain exclusively ravz-doc, ravz-editor, ravz-render, and ravz-extension, found: '$API_DEPS'" >&2
    exit 1
fi

# 5e. Verify every crate in bindings/* depends ONLY on ravz-api (§3.2 Rule 1).
for bind_toml in bindings/*/Cargo.toml; do
    BIND_DEPS="$(awk '
        /^\[dependencies\]/ { in_deps=1; next }
        /^\[/ { in_deps=0; next }
        in_deps && NF > 0 && $1 !~ /^#/ { print $1 }
    ' "$bind_toml" | sort)"
    if [[ "$BIND_DEPS" != "ravz-api" ]]; then
        echo "ERROR: $bind_toml [dependencies] must contain exclusively ravz-api, found: '$BIND_DEPS'" >&2
        exit 1
    fi
done

# 6. Verify packages/{wasm,core,web,react-native,react} package.json have zero external runtime dependencies.
ALLOWED_INTERNAL_DEPS='["@ravz/wasm","@ravz/core","@ravz/web"]'
for pkg_json in packages/wasm/package.json packages/core/package.json packages/web/package.json packages/react-native/package.json packages/react/package.json; do
  if [[ -f "$pkg_json" ]]; then
    node -e '
      const fs = require("fs");
      const filePath = process.argv[1];
      const allowedInternal = new Set(JSON.parse(process.argv[2]));
      const pkg = JSON.parse(fs.readFileSync(filePath, "utf8"));
      const deps = Object.keys(pkg.dependencies || {}).filter(d => !allowedInternal.has(d));
      if (deps.length > 0) {
        console.error(`ERROR: ${filePath} external dependencies must be empty, found:`, deps);
        process.exit(1);
      }
      const peers = Object.keys(pkg.peerDependencies || {});
      const badPeers = peers.filter(p => p !== "react" && p !== "react-native" && p !== "react-dom");
      if (badPeers.length > 0) {
        console.error(`ERROR: ${filePath} unexpected peerDependencies:`, badPeers);
        process.exit(1);
      }
      if (filePath.includes("packages/web/") && peers.length > 0) {
        console.error(`ERROR: ${filePath} (@ravz/web) must be framework-free (zero peerDependencies), found:`, peers);
        process.exit(1);
      }
      const devDeps = Object.keys(pkg.devDependencies || {});
      if (devDeps.length > 0) {
        console.error(`ERROR: ${filePath} devDependencies must be empty (zero external npm deps):`, devDeps);
        process.exit(1);
      }
      if (pkg.license !== "Apache-2.0 OR MIT") {
        console.error(`ERROR: ${filePath} license must be "Apache-2.0 OR MIT", found:`, pkg.license);
        process.exit(1);
      }
    ' "$pkg_json" "$ALLOWED_INTERNAL_DEPS"
  fi
done

# 7. Verify license/SBOM cleanliness across Cargo workspace manifests.
BAD_LICENSE="$(grep -L 'license' crates/*/Cargo.toml bindings/*/Cargo.toml || true)"
if [[ -n "$BAD_LICENSE" ]]; then
    echo "ERROR: Missing license field in Cargo manifests: $BAD_LICENSE" >&2
    exit 1
fi

echo "[zero-dep-audit] OK — 0 external crates, 0 runtime npm dependencies, and license parity verified."
