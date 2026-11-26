# Spike S-7 — Rendering Strategy: Design A vs Design B (`spikes/rendering-design-a-vs-b`)

- **Question:** Is Design B (Rust emits platform-neutral view model + incremental deltas; each platform draws natively) viable, and what would Design A (Rust owns text shaping, line breaking, and canvas painting) cost?
- **Hypothesis (H-R):** Design B wins decisively on binary size, IME/autocorrect/accessibility fidelity, and time-to-ship; Design A requires shipping shaping + BiDi + font fallback + hidden IME proxy + mirrored accessibility tree.
- **Decision Rule:** Choose Design B unless a must-have requirement (native IME, VoiceOver/TalkBack, RTL/BiDi, <16.7ms frame budget, small embeddable binary) is impossible in B and satisfied by A.
- **Method:** Compare measured Design B (`packages/react` + `packages/react-native` over `ravz_ffi.wasm` / C-ABI) against a Design A feature-gap and size-overhead matrix.
- **Pass/Fail Criteria:** Completed feature-gap matrix + measured Design B size/latency baselines + written recommendation feeding ADR S02.
- **Time Box:** 2 days.
- **Environment Needs:** Node.js + WASM build (web Design B); S-5/S-6 for final mobile confirmation.
- **Status:** Partially executed (Design B web/WASM + RN store measured; final mobile text-input confirmation awaits S-5/S-6 device runs).
