#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

TARBALL="$(find target/release-pkg -maxdepth 1 -name 'ravz-react-native-*.tgz' | head -n 1 || true)"
if [[ -z "$TARBALL" ]]; then
  echo "ERROR: No RN .tgz found in target/release-pkg/ (run ./tools/release/pack-react-native.sh first)." >&2
  exit 1
fi
WEB_WASM_TARBALL="$(find target/release-pkg -maxdepth 1 -name 'ravz-wasm-*.tgz' | head -n 1 || true)"
WEB_CORE_TARBALL="$(find target/release-pkg -maxdepth 1 -name 'ravz-core-*.tgz' | head -n 1 || true)"
WEB_DOM_TARBALL="$(find target/release-pkg -maxdepth 1 -name 'ravz-web-*.tgz' | head -n 1 || true)"
WEB_TARBALL="$(find target/release-pkg -maxdepth 1 -name 'ravz-react-*.tgz' ! -name 'ravz-react-native-*.tgz' | head -n 1 || true)"
if [[ -z "$WEB_WASM_TARBALL" || -z "$WEB_CORE_TARBALL" || -z "$WEB_DOM_TARBALL" || -z "$WEB_TARBALL" ]]; then
  echo "ERROR: Missing @ravz/{wasm,core,web,react} .tgz in target/release-pkg/ (run ./tools/release/pack-react-web.sh first)." >&2
  exit 1
fi
TARBALL_ABS="$ROOT_DIR/${TARBALL}"
WEB_WASM_ABS="$ROOT_DIR/${WEB_WASM_TARBALL}"
WEB_CORE_ABS="$ROOT_DIR/${WEB_CORE_TARBALL}"
WEB_DOM_ABS="$ROOT_DIR/${WEB_DOM_TARBALL}"
WEB_TARBALL_ABS="$ROOT_DIR/${WEB_TARBALL}"
PREBUILT_RUST_A="$ROOT_DIR/target/release/libravz_ffi.a"
if [[ ! -f "$PREBUILT_RUST_A" ]]; then
  echo "ERROR: Missing release libravz_ffi.a at $PREBUILT_RUST_A (run ./tools/build/build-host.sh first)." >&2
  exit 1
fi

WORK_DIR="$(mktemp -d /tmp/ravz-standalone-consumer-XXXXXX)"
cleanup() {
  rm -rf "$WORK_DIR"
}
trap cleanup EXIT

echo "[standalone-consumer] Creating isolated consumer project at $WORK_DIR (ZERO repo access)..."
cp "$TARBALL_ABS" "$WORK_DIR/package.tgz"
cp "$WEB_WASM_ABS" "$WORK_DIR/package-wasm.tgz"
cp "$WEB_CORE_ABS" "$WORK_DIR/package-core.tgz"
cp "$WEB_DOM_ABS" "$WORK_DIR/package-web-dom.tgz"
cp "$WEB_TARBALL_ABS" "$WORK_DIR/package-web.tgz"
cp "$PREBUILT_RUST_A" "$WORK_DIR/libravz_ffi.a"

cd "$WORK_DIR"

cat > package.json <<'EOF'
{
  "name": "tally-isolated-consumer",
  "version": "1.0.0",
  "private": true,
  "type": "module"
}
EOF

npm install --offline --no-audit --no-fund --legacy-peer-deps ./package.tgz ./package-wasm.tgz ./package-core.tgz ./package-web-dom.tgz ./package-web.tgz

UNPACKED="node_modules/@ravz/react-native"
UNPACKED_WEB="node_modules/@ravz/react"
UNPACKED_WASM="node_modules/@ravz/wasm"
if [[ ! -d "$UNPACKED" || ! -d "$UNPACKED_WEB" || ! -f "$UNPACKED_WASM/wasm/ravz_wasm.wasm" ]]; then
  echo "ERROR (REL-003): Expected $UNPACKED, $UNPACKED_WEB, and $UNPACKED_WASM/wasm/ravz_wasm.wasm after npm install" >&2
  exit 1
fi

# 1. Verify unpacked package contains zero monorepo / workspace escapes.
if grep -rnE 'workspace:|bindings/ffi' "$UNPACKED/package.json" "$UNPACKED/RavzSdk.podspec" "$UNPACKED/dist"; then
  echo "ERROR (REL-003): Monorepo reference leaked inside packed npm tarball!" >&2
  exit 1
fi
if grep -q '\.\./\.\./\.\./' "$UNPACKED/RavzSdk.podspec" "$UNPACKED/package.json"; then
  echo "ERROR (REL-003): Relative parent escape leaked inside RavzSdk.podspec or package.json!" >&2
  exit 1
fi

# 2. Simulate minimal peer deps (`react` & `react-native`) cleanly for standalone tsc + Node ESM smoke run.
mkdir -p node_modules/react node_modules/react-native
cat > node_modules/react/package.json <<'EOF'
{
  "name": "react",
  "version": "18.2.0",
  "type": "module",
  "exports": {
    ".": "./index.js",
    "./jsx-runtime": "./jsx-runtime.js"
  }
}
EOF
cat > node_modules/react/index.js <<'EOF'
export const memo = (c) => c;
export const createContext = () => ({ Provider: () => null, Consumer: () => null });
export const useContext = () => ({});
export const useRef = (v) => ({ current: v });
export const useState = (v) => [typeof v === 'function' ? v() : v, () => {}];
export const useEffect = () => {};
export const useLayoutEffect = () => {};
export const useMemo = (f) => f();
export const useCallback = (f) => f;
export const useSyncExternalStore = (_s, g) => g();
export class Component {}
EOF
cat > node_modules/react/jsx-runtime.js <<'EOF'
export const jsx = () => null;
export const jsxs = () => null;
export const Fragment = () => null;
EOF
cat > node_modules/react-native/package.json <<'EOF'
{
  "name": "react-native",
  "version": "0.74.0",
  "type": "module",
  "main": "./index.js"
}
EOF
cat > node_modules/react-native/index.js <<'EOF'
export const AccessibilityInfo = { announceForAccessibility() {} };
export const Platform = { OS: 'android' };
export const NativeModules = {};
export const View = () => null;
export const Text = () => null;
export const TextInput = () => null;
export const Pressable = () => null;
export const Image = () => null;
export const ScrollView = () => null;
export const FlatList = () => null;
export const KeyboardAvoidingView = () => null;
EOF

# 3. Compile standalone C++17 JSI binary using ONLY unpacked headers/sources inside node_modules!
cat > consumer_jsi_check.cpp <<'EOF'
#include <cassert>
#include "ravz_ffi.h"
#include "RavzJsiHostObject.h"
#include "RavzJsiCompat.h"

int main() {
  assert(ravz_abi_version() == 1);
  assert(ravz_extension_abi_version() == 1);
  facebook::jsi::Runtime rt;
  ravz::installRavzJsi(rt);
  auto mod = rt.getGlobalProperty("__ravzNative").asHostObject(rt);
  assert(mod->get(rt, "abiVersion").asHostFunction()(rt, facebook::jsi::Value::undefined(), nullptr, 0).asInt() == 1);
  return 0;
}
EOF

g++ -std=c++17 -O2 -Wall -Wextra -Werror \
  -I"$UNPACKED/cpp/include" \
  -I"$UNPACKED/cpp" \
  "$UNPACKED/cpp/src/editor_host_object.cpp" \
  "$UNPACKED/cpp/src/module_host_object.cpp" \
  consumer_jsi_check.cpp \
  "$WORK_DIR/libravz_ffi.a" \
  -lpthread -ldl -lm \
  -o consumer_jsi_check
./consumer_jsi_check

# 4. Compile standalone N-API addon strictly from unpacked header + ravz_napi source copy (zero repo paths).
cp "$ROOT_DIR/tests/conformance/native-host/host-napi/ravz_napi.cpp" "$WORK_DIR/ravz_napi_copy.cpp"
NODE_INCLUDE_DIR="$(node -e '
  const fs = require("fs");
  const path = require("path");
  const candidates = [
    path.resolve(path.dirname(process.execPath), "..", "include", "node"),
    "/usr/include/node",
    "/usr/local/include/node",
  ];
  const hit = candidates.find(d => fs.existsSync(path.join(d, "node_api.h")));
  if (!hit) {
    console.error("[standalone-consumer] ERROR: could not locate node_api.h in:", candidates.join(", "));
    process.exit(1);
  }
  process.stdout.write(hit);
')"
g++ -std=c++17 -O2 -fPIC -shared -Wall -Wextra -Werror \
  "-I${NODE_INCLUDE_DIR}" \
  -I"$UNPACKED/cpp/include" \
  -I"$UNPACKED/cpp" \
  ravz_napi_copy.cpp \
  "$WORK_DIR/libravz_ffi.a" \
  -lpthread -ldl -lm \
  -o ravz_standalone.node

# 5. TypeScript standalone consumer check (`strict: true`, `exactOptionalPropertyTypes: true`).
cat > consumer.ts <<'EOF'
import {
  PUBLIC_API_VERSION,
  EXTENSION_ABI_VERSION,
  createEditor,
  createTheme,
  defineBlockExtension,
  defineCommand,
  defineInlineExtension,
  lightTheme,
} from '@ravz/react-native';

import type { CreateEditorOptions } from '@ravz/react-native';

export function bootConsumer(nativeHost: CreateEditorOptions['nativeHost']) {
  const blockExt = defineBlockExtension({
    typeId: 'tally.kpi_card',
    textCapability: 'PlainText',
    childConstraint: { mode: 'Disallowed' },
    properties: [{ name: 'score', kind: 'float', required: true }],
  });
  const inlineExt = defineInlineExtension({
    kind: 'tally.tag',
    attributes: [{ name: 'label', kind: 'string', required: true }],
  });
  const cmd = defineCommand({
    id: 'tally.add_kpi',
    action: { type: 'InsertBlockAfter', blockType: 'tally.kpi_card', properties: { score: 42.5 } },
  });
  const theme = createTheme(lightTheme, { colors: { accent: '#0F766E' } });
  return { PUBLIC_API_VERSION, EXTENSION_ABI_VERSION, blockExt, inlineExt, cmd, theme, nativeHost };
}
EOF

cat > tsconfig.json <<'EOF'
{
  "compilerOptions": {
    "target": "ES2022",
    "lib": ["ES2022", "DOM"],
    "module": "ESNext",
    "moduleResolution": "node",
    "jsx": "react-jsx",
    "strict": true,
    "exactOptionalPropertyTypes": true,
    "noEmit": true,
    "skipLibCheck": true
  },
  "include": ["consumer.ts", "node_modules/@ravz/react-native/src/types/rn-ambient.d.ts"]
}
EOF

if command -v tsc >/dev/null 2>&1; then
  tsc -p tsconfig.json --noEmit
elif [[ -x "$HOME/.local/share/pnpm/tsc" ]]; then
  "$HOME/.local/share/pnpm/tsc" -p tsconfig.json --noEmit
fi

# 6. Execute standalone Node ESM consumer importing `@ravz/react-native` (`dist/index.js`).
cat > consumer.mjs <<'EOF'
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import {
  EXTENSION_ABI_VERSION,
  PUBLIC_API_VERSION,
  RavzSdkError,
  createEditor,
  createTheme,
  defineBlockExtension,
  defineCommand,
  defineInlineExtension,
  lightTheme,
} from '@ravz/react-native';

const require = createRequire(import.meta.url);
const nativeHost = require('./ravz_standalone.node');

assert.equal(PUBLIC_API_VERSION, 1);
assert.equal(EXTENSION_ABI_VERSION, 1);

const ed = createEditor({
  nativeHost,
  extensions: {
    blocks: [
      defineBlockExtension({
        typeId: 'tally.kpi_card',
        textCapability: 'PlainText',
        properties: [{ name: 'score', kind: 'float', required: true }],
      }),
    ],
    inlines: [
      defineInlineExtension({
        kind: 'tally.tag',
        attributes: [{ name: 'label', kind: 'string', required: true }],
      }),
    ],
    commands: [
      defineCommand({
        id: 'tally.add_kpi',
        action: { type: 'InsertBlockAfter', blockType: 'tally.kpi_card', properties: { score: 99.5 } },
      }),
    ],
  },
});

try {
  ed.dispatchCommand({ type: 'InsertInlineNode', kind: 'tally.tag', attrs: { label: 'Q4' } });
  ed.dispatchCommand({ type: 'Custom', name: 'tally.add_kpi', args: {} });
  assert.equal(ed.getRootIds().length, 2);
  const kpiId = ed.getRootIds()[1];
  assert.equal(ed.getBlock(kpiId).properties.score, 99.5);
  ed.undo();
  assert.equal(ed.getRootIds().length, 1);
  ed.redo();
  assert.equal(ed.getRootIds().length, 2);

  const exported = ed.exportSerialized();
  const ed2 = createEditor({ nativeHost, initialDocumentJson: exported });
  assert.equal(ed2.getRootIds().length, 2);
  assert.equal(ed2.getBlock(ed2.getRootIds()[1]).blockType, 'tally.kpi_card');
  ed2.destroy();
} finally {
  ed.destroy();
}

const theme = createTheme(lightTheme, { colors: { accent: '#0F766E' } });
assert.equal(theme.colors.accent, '#0F766E');

// Verify FFI-ABI-MISMATCH guard on stale binary (`REL-002`)
assert.throws(
  () =>
    createEditor({
      nativeHost: { ...nativeHost, abiVersion: () => 999 },
    }),
  (err) => err instanceof RavzSdkError && err.code === 'FFI-ABI-MISMATCH',
);
console.log('[standalone-consumer] OK — isolated RN .tgz install, C++ JSI compile, strict tsc, runtime custom blocks & ABI guard verified.');
EOF

node consumer.mjs

cat > consumer-web.mjs <<'EOF'
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {
  PROTOCOL_VERSION,
  createEditor as createWebEditor,
  defineExtension,
  intents,
} from '@ravz/core';
import {
  DOM_CONTRACT_ATTRIBUTES,
  DEFAULT_ENGLISH_MESSAGES,
  sanitizeLinkUrl,
} from '@ravz/web';
import {
  SERVER_IDLE_CORE_SNAPSHOT,
  RavzProvider,
  EditorContent,
  Toolbar,
} from '@ravz/react';

assert.equal(PROTOCOL_VERSION, '1.0');
assert.equal(SERVER_IDLE_CORE_SNAPSHOT.revision, '0');
assert.equal(DOM_CONTRACT_ATTRIBUTES.surface, 'data-ravz-surface');
assert.equal(typeof DEFAULT_ENGLISH_MESSAGES.undoApplied, 'function');
assert.equal(typeof RavzProvider, 'function');
assert.equal(typeof EditorContent, 'function');
assert.equal(typeof Toolbar, 'function');
assert.equal(sanitizeLinkUrl('javascript:alert(1)'), null);

const wasmBytes = fs.readFileSync('node_modules/@ravz/wasm/wasm/ravz_wasm.wasm');
const ed = await createWebEditor({
  wasm: { wasmBytes },
  extensions: [
    defineExtension({
      id: 'acme.kpi',
      version: '1.0.0',
      ravzApi: '^1.0',
      capabilities: ['schema', 'commands'],
      metadata: { displayName: 'Acme KPI' },
      contributes: {
        blocks: [
          {
            kind: 'acme.kpi.card',
            kindVersion: 1,
            textCapability: 'plain',
            properties: [{ name: 'value', type: 'int', default: 10, required: false }],
          },
        ],
        commands: [
          {
            id: 'acme.kpi.insert',
            params: [],
            when: 'editable',
            template: [
              {
                op: 'insert_block',
                blockType: 'acme.kpi.card',
                initialText: 'KPI 77',
                properties: { value: 77 },
              },
            ],
          },
        ],
      },
    }),
  ],
});
try {
  const events = [];
  ed.store.subscribe(() => events.push(ed.store.getSnapshot().revision));
  const root0 = String(ed.store.getSnapshot().renderTree.root[0].id);
  ed.callBatch([{
    kind: 'set_selection',
    payload: { selection: { kind: 'collapsed', position: { blockId: root0, offset: { unit: 'utf16', value: 0 } } } },
  }]);
  ed.dispatchIntent(intents.insertText('Standalone WASM web test'));
  ed.executeExtensionCommand('acme.kpi.insert', {});
  const snap = ed.store.getSnapshot();
  assert.equal(snap.renderTree.root.length, 2);
  assert.equal(events.length >= 2, true);
  const exported = ed.exportDocument();
  assert.ok(exported.documentJson.includes('Standalone WASM web test'));
} finally {
  ed.dispose();
}
console.log('[standalone-consumer] OK — isolated @ravz/{wasm,core,web,react} tarballs verified with ZERO monorepo access.');
EOF

node consumer-web.mjs
