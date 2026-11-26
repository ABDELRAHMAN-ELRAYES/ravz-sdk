# Spike S-8 — Web Editing Surface (`spikes/web-editing-surface`)

- **Question:** Which browser editing surface keeps Rust authoritative while preserving native IME, spell-check, clipboard, selection, and screen-reader support?
- **Hypothesis (H-W):** Candidate 1 (`contenteditable` / block-scoped native inputs with `beforeinput` interception + `INP-002` composition lock) is the most portable across Chromium, Firefox, and Safari; Candidate 2 (`EditContext` API) is Chromium-only; Candidate 4 (DOM-as-source-of-truth) is rejected a priori.
- **Method:** Evaluate Candidates 1–4 against browser support facts (dated 2026-11-26), run automated WASM + React web regression tests (`tests/conformance/wasm/`), and document manual CJK/Arabic/VoiceOver/NVDA browser matrix protocol.
- **Pass/Fail Criteria:** Evidence-based candidate comparison + automated WASM web regression pass + documented gaps for Phase 6 ADR W01.
- **Time Box:** 2 days.
- **Environment Needs:** Node.js, Chromium/Firefox/WebKit.
- **Status:** Partially executed (Node WASM + React web conformance automated; cross-browser CJK/mobile Safari manual matrix documented for human execution).
