# Phase 04 — Operations, Verification & Testing Matrix

## 1. Automated Verification Coverage

| Suite | Command | Verified Invariants |
| --- | --- | --- |
| Rust Core & Extension Tests | `cargo test -p ravz-editor -p ravz-editor -p ravz-ffi` | `FiniteF64` ordering/JSON parity, `EXT-REG-*` / `EXT-ABI-*`, sealed registries (`EXT-REG-SEALED`), `InsertInlineNode` & `UpdateBlockProperties` undo/redo, `UnknownBlockPolicy::PreserveInert` vs `Reject` |
| Rust Extension Conformance | `cargo test -p ravz-conformance --test conformance` | `contracts/vectors/editor/extensions/v1-declarative-extensions.json` (`EXT-001`..`EXT-006`) |
| Architecture & Leak Guards | `./tools/arch-check/verify-architecture.sh` | Zero internal export leaks (`EditorStore`, `useBlock`, `EditorInputAdapter`, `ClipboardController`, `GeometryRegistry`) in `packages/react-native/src/index.ts` (`API-001`), FFI header parity (`18` C-ABI symbols) |
| C++17 ASan / LSan Suite | `./target/host-tests/ffi_jsi_asan_test` | `ravz_extension_abi_version() == 1`, `ravz_editor_create_with_extensions`, `EXT-REG-RESERVED-PREFIX`, JSI manifest lifecycle with 0 ASan/LSan leaks |
| Cross-Language JSI/FFI Conformance | `node --import ./tests/conformance/support/register-ts-resolve.mjs tests/conformance/react-native/run-jsi-conformance.mjs` | Runs `extensions/v1-declarative-extensions.json` plus all Phase 1–3 suites end-to-end across N-API & `libravz_ffi.a` |
| Public API & Extension Integration Tests | `node --import ./tests/conformance/support/register-ts-resolve.mjs --test tests/conformance/react-native/extensions_and_public_api.test.mjs` | `API-001` export surface check, `EXT-001`..`005` TS-to-Rust round-trip, `API-REGISTRY-SEALED`, `UnknownBlockPolicy` preserve vs `strictSchema: true`, `RND-CUSTOM-RENDER-FAILED` fault isolation, `createTheme` + `THM-INVALID-TOKEN`, `KeymapResolver` 3-layer precedence, `filterSlashItems` |
| Strict TypeScript Check | `tsc -p packages/react-native/tsconfig.json --noEmit && tsc -p apps/example-react-native-bare/tsconfig.json --noEmit` | Compiles SDK + `tallyExtensions.tsx` showcase with `strict: true` and `exactOptionalPropertyTypes: true` |

## 2. Demo Showcase (`apps/example-react-native-bare/tallyExtensions.tsx`)

The demo app registers `tally.metric_card`, `tally.mention`, custom commands, custom theme overrides via `createTheme`, custom toolbar/slash items, and custom shortcuts using exclusively `@ravz/react-native`'s stabilized public entrypoint (`packages/react-native/src/index.ts`). Live React Native runtime rendering remains **Pending Hardware/Simulator Run** on physical Android/iOS targets (Linux host verifies compilation, N-API FFI execution, and pure fault-isolation logic).
