#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

echo "[architecture] Verifying crate boundaries, safety attributes, and forbidden APIs..."

# 1. Enforce #![forbid(unsafe_code)] in every core crate root (including ravz-extension & ravz-api).
for crate_root in \
    "crates/ravz-doc/src/lib.rs" \
    "crates/ravz-editor/src/lib.rs" \
    "crates/ravz-render/src/lib.rs" \
    "crates/ravz-extension/src/lib.rs" \
    "crates/ravz-api/src/lib.rs" \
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
DOC_TREE="$(cargo tree --color never -p ravz-doc --edges normal --prefix none)"
if [[ "$(echo "$DOC_TREE" | wc -l)" -ne 1 ]]; then
    echo "ERROR: ravz-doc must not depend on any crate:" >&2
    echo "$DOC_TREE" >&2
    exit 1
fi

ED_TREE="$(cargo tree --color never -p ravz-editor --edges normal --prefix none | sed 's/ (\*)$//' | sort -u)"
EXPECTED_ED=$'ravz-doc v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-doc)\nravz-editor v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-editor)'
if [[ "$ED_TREE" != "$EXPECTED_ED" ]]; then
    echo "ERROR: ravz-editor normal dependencies must be exclusively ravz-doc:" >&2
    echo "$ED_TREE" >&2
    exit 1
fi

REN_TREE="$(cargo tree --color never -p ravz-render --edges normal --no-default-features --prefix none | sed 's/ (\*)$//' | sort -u)"
EXPECTED_REN=$'ravz-doc v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-doc)\nravz-editor v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-editor)\nravz-render v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-render)'
if [[ "$REN_TREE" != "$EXPECTED_REN" ]]; then
    echo "ERROR: ravz-render normal dependencies must be exclusively ravz-doc and ravz-editor:" >&2
    echo "$REN_TREE" >&2
    exit 1
fi

EXT_TREE="$(cargo tree --color never -p ravz-extension --edges normal --no-default-features --prefix none | sed 's/ (\*)$//' | sort -u)"
EXPECTED_EXT=$'ravz-doc v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-doc)\nravz-editor v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-editor)\nravz-extension v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-extension)\nravz-render v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-render)'
if [[ "$EXT_TREE" != "$EXPECTED_EXT" ]]; then
    echo "ERROR: ravz-extension normal dependencies must be exclusively ravz-doc, ravz-editor, and ravz-render:" >&2
    echo "$EXT_TREE" >&2
    exit 1
fi

API_TREE="$(cargo tree --color never -p ravz-api --edges normal --no-default-features --prefix none | sed 's/ (\*)$//' | sort -u)"
EXPECTED_API_PHASE4=$'ravz-api v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-api)\nravz-doc v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-doc)\nravz-editor v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-editor)\nravz-render v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-render)'
EXPECTED_API_PHASE5=$'ravz-api v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-api)\nravz-doc v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-doc)\nravz-editor v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-editor)\nravz-extension v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-extension)\nravz-render v0.1.0 ('"$ROOT_DIR"$'/crates/ravz-render)'
if [[ "$API_TREE" != "$EXPECTED_API_PHASE4" && "$API_TREE" != "$EXPECTED_API_PHASE5" ]]; then
    echo "ERROR: ravz-api normal dependencies must be exclusively ravz-doc, ravz-editor, ravz-render, and ravz-extension:" >&2
    echo "$API_TREE" >&2
    exit 1
fi

if echo "$DOC_TREE $ED_TREE $REN_TREE $EXT_TREE $API_TREE" | grep -q 'ravz-conformance'; then
    echo "ERROR: ravz-conformance must never be a runtime dependency of core or ravz-api crates." >&2
    exit 1
fi

if grep -q 'ravz-conformance' crates/ravz-doc/Cargo.toml crates/ravz-editor/Cargo.toml crates/ravz-extension/Cargo.toml crates/ravz-api/Cargo.toml; then
    echo "ERROR: ravz-conformance must never be referenced by ravz-doc, ravz-editor, ravz-extension, or ravz-api manifests." >&2
    exit 1
fi

# 3b. Enforce Phase 4/5 §3.2 Rule 1: every crate in bindings/* depends ONLY on ravz-api.
for bind_toml in bindings/wasm/Cargo.toml bindings/uniffi/Cargo.toml bindings/ffi/Cargo.toml; do
    if grep -E '^\s*ravz-(doc|editor|render|extension|conformance)\s*=' "$bind_toml"; then
        echo "ERROR: Binding crate $bind_toml bypasses ravz-api!" >&2
        exit 1
    fi
done

# 4. Enforce forbidden OS/time/IO/env/net imports in core domain, extension host, & facade crates.
FORBIDDEN_REGEX='std::(fs|net|env|process)|SystemTime|Instant'
if grep -rnE "$FORBIDDEN_REGEX" crates/ravz-doc/src crates/ravz-editor/src crates/ravz-render/src crates/ravz-extension/src crates/ravz-api/src
then
    echo "ERROR: Forbidden OS/time/IO/network/env symbol imported in core domain or facade crates!" >&2
    exit 1
fi

# 5. Enforce safety fences & C-ABI header parity across bindings/{wasm,uniffi,ffi}.
for bind_lib in bindings/wasm/src/lib.rs bindings/uniffi/src/lib.rs bindings/ffi/src/lib.rs; do
    if ! grep -q '^#!\[deny(unsafe_op_in_unsafe_fn)\]' "$bind_lib"; then
        echo "ERROR: Missing #![deny(unsafe_op_in_unsafe_fn)] in $bind_lib" >&2
        exit 1
    fi
done
if ! grep -rq 'catch_unwind' bindings/ffi/src; then
    echo "ERROR: Missing std::panic::catch_unwind panic fence in bindings/ffi/src" >&2
    exit 1
fi
if ! grep -rq 'catch_panic' bindings/wasm/src || ! grep -rq 'catch_panic' bindings/uniffi/src; then
    echo "ERROR: Missing catch_panic fence in bindings/wasm or bindings/uniffi" >&2
    exit 1
fi

RUST_FFI_SYMS="$(grep -rohE 'pub (unsafe )?extern "C" fn [a-zA-Z0-9_]+' bindings/ffi/src | awk '{print $NF}' | sort -u)"
HEADER_FFI_SYMS="$(grep -oE 'ravz_[a-z0-9_]+\(' bindings/ffi/include/ravz_ffi.h | sed 's/($//' | sort -u)"
if [[ "$RUST_FFI_SYMS" != "$HEADER_FFI_SYMS" ]]; then
    echo "ERROR: C-ABI symbol mismatch between bindings/ffi/src/lib.rs and include/ravz_ffi.h!" >&2
    diff -u <(echo "$RUST_FFI_SYMS") <(echo "$HEADER_FFI_SYMS") || true
    exit 1
fi

RUST_UNIFFI_SYMS="$(grep -rohE 'pub (unsafe )?extern "C" fn [a-zA-Z0-9_]+' bindings/uniffi/src | awk '{print $NF}' | sort -u)"
HEADER_UNIFFI_SYMS="$(grep -oE 'ravz_uniffi_[a-z0-9_]+\(' bindings/uniffi/include/ravz_uniffi.h | sed 's/($//' | sort -u)"
if [[ "$RUST_UNIFFI_SYMS" != "$HEADER_UNIFFI_SYMS" ]]; then
    echo "ERROR: C-ABI symbol mismatch between bindings/uniffi/src/lib.rs and include/ravz_uniffi.h!" >&2
    diff -u <(echo "$RUST_UNIFFI_SYMS") <(echo "$HEADER_UNIFFI_SYMS") || true
    exit 1
fi

# 6. Verify packages/{react-native,web,react} package exports and src/index.ts hide internal stores, adapters, & bridges (API-001).
for pkg_dir in packages/react-native packages/web packages/react; do
  if [[ -f "$pkg_dir/package.json" && -f "$pkg_dir/src/index.ts" ]]; then
    node -e '
      const fs = require("fs");
      const dir = process.argv[1];
      const pkg = JSON.parse(fs.readFileSync(`${dir}/package.json`, "utf8"));
      const ex = Object.keys(pkg.exports || {});
      const allowedSubpaths = dir === "packages/react-native" ? ["."] : [".", "./testing"];
      if (ex.length === 0 || !ex.includes(".") || ex.some(k => !allowedSubpaths.includes(k))) {
        console.error(`ERROR: ${dir}/package.json exports must expose only ${JSON.stringify(allowedSubpaths)}, found:`, ex);
        process.exit(1);
      }
      const idx = fs.readFileSync(`${dir}/src/index.ts`, "utf8");
      for (const forbidden of ["EditorStore", "InteractionStore", "useBlock", "EditorInputAdapter", "ClipboardController", "GeometryRegistry", "NativeBridgeClient", "getInternalEditorAccess", "./bridge", "./store", "./adapter", "./internal", "./primitives/internal", "@ravz/wasm", "@ravz/testing"]) {
        if (idx.includes(forbidden)) {
          console.error(`ERROR (API-001): ${dir}/src/index.ts leaks internal symbol or module:`, forbidden);
          process.exit(1);
        }
      }
    ' "$pkg_dir"
  fi
done

# 7. Ensure deferred UI / future-phase directories have not been scaffolded prematurely (§2.3).
for deferred in \
    "bindings/kotlin" "bindings/swift" "bindings/dart" \
    "native/flutter" "native/ios/Sources/RavzUI" "native/android/ravz-ui"
do
    if [[ -e "$deferred" ]]; then
        echo "ERROR: Out-of-scope future-phase directory '$deferred' exists in Phase 4!" >&2
        exit 1
    fi
done

# 8. Ensure native/ios/Sources/RavzCore and native/android/ravz-core stay UI-framework-free (§14.2).
if grep -rnE 'import[[:space:]]+(UIKit|SwiftUI|AppKit|Combine)' native/ios/Sources/RavzCore/; then
    echo "ERROR: Forbidden UI/Combine import in headless native/ios/Sources/RavzCore!" >&2
    exit 1
fi
if grep -rnE 'import[[:space:]]+(android\.view\.|androidx\.compose\.|kotlinx\.coroutines\.flow\.)' native/android/ravz-core/src/; then
    echo "ERROR: Forbidden Android UI/Flow import in headless native/android/ravz-core!" >&2
    exit 1
fi

echo "[architecture] OK — inward crate graph, core/ravz-api #![forbid(unsafe_code)], bindings->ravz-api isolation, C-ABI header parity, and pure std isolation verified."
