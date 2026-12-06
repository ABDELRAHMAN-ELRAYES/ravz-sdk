#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

echo "[build-host] Building ravz-ffi (debug + stripped path-remapped release)..."
cargo build -p ravz-ffi
RUSTFLAGS="${RUSTFLAGS:-} -C opt-level=s --remap-path-prefix=${ROOT_DIR}=/ravz-sdk" cargo build -p ravz-ffi --release

mkdir -p target/host-tests target/host-napi target/host-stripped target/symbols/host

# Preserve debug symbols for release triage before stripping distributed binary (`ADR-P04`).
cp target/release/libravz_ffi.so target/symbols/host/libravz_ffi.so.debug
cp target/release/libravz_ffi.so target/host-stripped/libravz_ffi.so
if command -v strip >/dev/null 2>&1; then
  strip --strip-unneeded target/host-stripped/libravz_ffi.so
fi

echo "[build-host] Building C++17 ASan + UBSan FFI/JSI test harness..."
g++ -std=c++17 -O1 -g -Wall -Wextra -Werror \
  -fsanitize=address,undefined -fno-omit-frame-pointer \
  -Ibindings/ffi/include \
  -Ipackages/react-native/cpp \
  packages/react-native/cpp/src/editor_host_object.cpp \
  packages/react-native/cpp/src/module_host_object.cpp \
  tests/conformance/native-host/ffi_jsi_asan_test.cpp \
  target/debug/libravz_ffi.a \
  -lpthread -ldl -lm \
  -o target/host-tests/ffi_jsi_asan_test

echo "[build-host] Building Node N-API real-FFI integration addon..."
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
    console.error("[build-host] ERROR: could not locate node_api.h in:", candidates.join(", "));
    process.exit(1);
  }
  process.stdout.write(hit);
')"
g++ -std=c++17 -O2 -fPIC -shared -Wall -Wextra -Werror \
  "-I${NODE_INCLUDE_DIR}" \
  -Ibindings/ffi/include \
  -Ipackages/react-native/cpp \
  tests/conformance/native-host/host-napi/ravz_napi.cpp \
  target/release/libravz_ffi.a \
  -lpthread -ldl -lm \
  -o target/host-napi/ravz_napi.node

echo "[build-host] Generating compile_commands.json for C++ IDE / clangd..."
node -e '
  const fs = require("fs");
  const root = process.argv[1];
  const commonFlags = `-std=c++17 -Wall -Wextra -I${root}/bindings/ffi/include -I${root}/packages/react-native/cpp`;
  const db = [
    {
      directory: root,
      file: `${root}/packages/react-native/cpp/src/editor_host_object.cpp`,
      command: `clang++ ${commonFlags} -c ${root}/packages/react-native/cpp/src/editor_host_object.cpp`,
    },
    {
      directory: root,
      file: `${root}/packages/react-native/cpp/src/module_host_object.cpp`,
      command: `clang++ ${commonFlags} -c ${root}/packages/react-native/cpp/src/module_host_object.cpp`,
    },
    {
      directory: root,
      file: `${root}/packages/react-native/android/src/main/cpp/cpp-adapter.cpp`,
      command: `clang++ ${commonFlags} -c ${root}/packages/react-native/android/src/main/cpp/cpp-adapter.cpp`,
    },
    {
      directory: root,
      file: `${root}/tests/conformance/native-host/ffi_jsi_asan_test.cpp`,
      command: `clang++ ${commonFlags} -c ${root}/tests/conformance/native-host/ffi_jsi_asan_test.cpp`,
    },
    {
      directory: root,
      file: `${root}/tests/conformance/native-host/host-napi/ravz_napi.cpp`,
      command: `clang++ ${commonFlags} -I${process.argv[2]} -c ${root}/tests/conformance/native-host/host-napi/ravz_napi.cpp`,
    },
  ];
  fs.writeFileSync(`${root}/compile_commands.json`, JSON.stringify(db, null, 2) + "\n");
' "$ROOT_DIR" "$NODE_INCLUDE_DIR"

echo "[build-host] OK — built target/host-tests/ffi_jsi_asan_test, target/host-napi/ravz_napi.node, target/host-stripped/libravz_ffi.so, and compile_commands.json"
