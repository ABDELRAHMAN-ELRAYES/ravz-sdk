#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

echo "[architecture] Verifying crate boundaries, safety attributes, and forbidden APIs..."

# 1. Enforce #![forbid(unsafe_code)] in every core crate root.
for crate_root in \
    "crates/ravz-doc/src/lib.rs" \
    "crates/ravz-editor/src/lib.rs" \
    "crates/ravz-render/src/lib.rs" \
    "crates/ravz-conformance/src/lib.rs"
do
    if ! grep -q '^#!\[forbid(unsafe_code)\]' "$crate_root"; then
        echo "ERROR: Missing #![forbid(unsafe_code)] in $crate_root" >&2
        exit 1
    fi
done

# 2. Enforce zero unsafe blocks, fns, traits, impls, or externs in crates/ source files.
if grep -rnE '(^|[^a-zA-Z0-9_])unsafe[[:space:]]*(\{|fn[^a-zA-Z0-9_]|impl[^a-zA-Z0-9_]|trait[^a-zA-Z0-9_]|extern[^a-zA-Z0-9_])' crates/*/src/; then
    echo "ERROR: Forbidden unsafe usage found in crates/!" >&2
    exit 1
fi

# 3. Verify inward dependency graph via cargo tree.
DOC_TREE="$(cargo tree -p ravz-doc --edges normal --prefix none)"
if [[ "$(echo "$DOC_TREE" | wc -l)" -ne 1 ]]; then
    echo "ERROR: ravz-doc must not depend on any crate:" >&2
    echo "$DOC_TREE" >&2
    exit 1
fi

ED_TREE="$(cargo tree -p ravz-editor --edges normal --prefix none | sort -u)"
EXPECTED_ED=$'ravz-doc v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-doc)\nravz-editor v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-editor)'
if [[ "$ED_TREE" != "$EXPECTED_ED" ]]; then
    echo "ERROR: ravz-editor normal dependencies must be exclusively ravz-doc:" >&2
    echo "$ED_TREE" >&2
    exit 1
fi

REN_TREE="$(cargo tree -p ravz-render --edges normal --no-default-features --prefix none | sort -u)"
EXPECTED_REN=$'ravz-doc v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-doc)\nravz-editor v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-editor)\nravz-render v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-render)'
if [[ "$REN_TREE" != "$EXPECTED_REN" ]]; then
    echo "ERROR: ravz-render normal dependencies must be exclusively ravz-doc and ravz-editor:" >&2
    echo "$REN_TREE" >&2
    exit 1
fi

if echo "$DOC_TREE $ED_TREE $REN_TREE" | grep -q 'ravz-conformance'; then
    echo "ERROR: ravz-conformance must never be a runtime dependency of ravz-doc, ravz-editor, or ravz-render." >&2
    exit 1
fi

if grep -q 'ravz-conformance' crates/ravz-doc/Cargo.toml crates/ravz-editor/Cargo.toml; then
    echo "ERROR: ravz-conformance must never be referenced by ravz-doc or ravz-editor manifests." >&2
    exit 1
fi

# 4. Enforce forbidden OS/time/IO/env/net imports in core domain crates.
FORBIDDEN_REGEX='std::(fs|net|env|process)|SystemTime|Instant'
if grep -rnE "$FORBIDDEN_REGEX" crates/ravz-doc/src crates/ravz-editor/src crates/ravz-render/src
then
    echo "ERROR: Forbidden OS/time/IO/network/env symbol imported in core domain crates!" >&2
    exit 1
fi

# 5. Enforce bindings/ffi safety fence & header parity.
if ! grep -q '^#!\[deny(unsafe_op_in_unsafe_fn)\]' bindings/ffi/src/lib.rs; then
    echo "ERROR: Missing #![deny(unsafe_op_in_unsafe_fn)] in bindings/ffi/src/lib.rs" >&2
    exit 1
fi
if ! grep -rq 'catch_unwind' bindings/ffi/src; then
    echo "ERROR: Missing std::panic::catch_unwind panic fence in bindings/ffi/src" >&2
    exit 1
fi

RUST_FFI_SYMS="$(grep -rohE 'pub (unsafe )?extern "C" fn [a-zA-Z0-9_]+' bindings/ffi/src | awk '{print $NF}' | sort -u)"
HEADER_FFI_SYMS="$(grep -oE 'ravz_[a-z0-9_]+\(' bindings/ffi/include/ravz_ffi.h | sed 's/($//' | sort -u)"
if [[ "$RUST_FFI_SYMS" != "$HEADER_FFI_SYMS" ]]; then
    echo "ERROR: C-ABI symbol mismatch between bindings/ffi/src/lib.rs and include/ravz_ffi.h!" >&2
    diff -u <(echo "$RUST_FFI_SYMS") <(echo "$HEADER_FFI_SYMS") || true
    exit 1
fi

# 6. Verify packages/react-native & packages/react package exports and src/index.ts hide internal stores, adapters, & bridges (API-001).
for pkg_dir in packages/react-native packages/react; do
  if [[ -f "$pkg_dir/package.json" ]]; then
    node -e '
      const fs = require("fs");
      const dir = process.argv[1];
      const pkg = JSON.parse(fs.readFileSync(`${dir}/package.json`, "utf8"));
      const ex = Object.keys(pkg.exports || {});
      if (ex.length !== 1 || ex[0] !== ".") {
        console.error(`ERROR: ${dir}/package.json exports must expose only ".", found:`, ex);
        process.exit(1);
      }
      const idx = fs.readFileSync(`${dir}/src/index.ts`, "utf8");
      for (const forbidden of ["EditorStore", "InteractionStore", "useBlock", "EditorInputAdapter", "ClipboardController", "GeometryRegistry", "NativeBridgeClient", "getInternalEditorAccess", "./bridge", "./store", "./adapter"]) {
        if (idx.includes(forbidden)) {
          console.error(`ERROR (API-001): ${dir}/src/index.ts leaks internal symbol or module:`, forbidden);
          process.exit(1);
        }
      }
    ' "$pkg_dir"
  fi
done

# 7. Ensure deferred Part 6 directories have not been scaffolded prematurely.
for deferred in \
    "bindings/kotlin" "bindings/swift" "bindings/dart" \
    "native/android" "native/ios" "native/flutter"
do
    if [[ -e "$deferred" ]]; then
        echo "ERROR: Out-of-scope Part 6 directory '$deferred' exists in Part 3!" >&2
        exit 1
    fi
done

echo "[architecture] OK — inward crate graph, core #![forbid(unsafe_code)], FFI catch_unwind + header parity, and pure std isolation verified."
