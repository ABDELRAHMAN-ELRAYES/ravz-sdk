# Phase 0 Spikes

Throwaway evidence-producing experiments isolated from the main Cargo workspace (`exclude = ["spikes"]`). Production code in `crates/`, `bindings/`, and `packages/` must never import from `spikes/`.

## Shared Toy Model
- `spikes/toy-engine/`: pure-`std` Rust toy model (paragraph blocks, bold ranges, UTF-8 & UTF-16 offset modes, batched ops returning block-level replacement patches, dispose, `catch_unwind` panic trap).

## Spike Index
| ID | Directory | Status on Linux x86_64 Host |
| --- | --- | --- |
| S-1 | `spikes/wasm-boundary/` | **Executed** (pure-`std` WASM in Node.js; browser matrix partially executed) |
| S-2 | `spikes/uniffi-boundary/` | **Not executed in this environment** (no Xcode/Swift/Android NDK; pure-`std` C-ABI already measured via `ravz-ffi`) |
| S-3 | `spikes/rn-route/` | **Partially executed** (Linux host C++ JSI/ASan & N-API verified; Android/iOS device build pending NDK/Xcode) |
| S-4 | `spikes/flutter-route/` | **Not executed in this environment** (no Flutter/Dart SDK installed) |
| S-5 | `spikes/mobile-text-input-ios/` | **Not executed in this environment** (requires macOS + iOS physical device) |
| S-6 | `spikes/mobile-text-input-android/` | **Not executed in this environment** (requires Android NDK + physical Android devices) |
| S-7 | `spikes/rendering-design-a-vs-b/` | **Partially executed** (feature-gap matrix + Design B web/WASM latency & size measured; native device rows pending S-5/S-6) |
| S-8 | `spikes/web-editing-surface/` | **Partially executed** (candidate analysis + Chromium/Node harness; multi-browser CJK/mobile Safari manual matrix pending) |
