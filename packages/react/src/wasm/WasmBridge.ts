// Backward-compatible barrel — all existing imports of WasmBridge still resolve.
export type { RavzWasmExports } from './exports';
export {
  isRavzWasmInitialized,
  getRavzWasmMemoryBytes,
  initRavzWasmSync,
  initRavzWasm,
  getRavzWasmHost,
} from './lifecycle';
