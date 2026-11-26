# ADR-E05: `InputIntent`, Commit-on-End `CompositionState` & Remote Queueing

- **Status:** Accepted with unproven assumptions (physical iOS `UITextView` & Android OEM IME hardware checklist `R-01` pending)
- **Date:** 2026-11-05 (updated 2026-11-26)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/input/{intents.rs, composition.rs}`, `crates/ravz-editor/src/dispatch/{intent_dispatch.rs, seams.rs}`

## Context

`keydown` events cannot represent mobile soft keyboards, CJK syllable composition (Japanese Romaji-to-Kanji, Chinese Pinyin, Korean Hangul Jamo), dead keys, autocorrect range replacements, or voice dictation. Applying every intermediate IME syllable directly to `Document` pollutes `HistoryStack` and triggers view re-renders that tear down native iOS/Android marked-text sessions. At the same time, remote transactions arriving mid-composition on the composing block can invalidate the composing range if applied immediately.

## Decision

1. **Platform-Neutral `InputIntent` Vocabulary:** Adapters translate native events into typed `InputIntent`s (`InsertText`, `ReplaceRange` in UTF-16 units, `DeleteBackward`/`DeleteForward` with `DeleteUnit::{Grapheme, Word, Line}`, `InsertParagraph`, `InsertHardBreak`, `StartComposition`, `UpdateComposition`, `CommitComposition`, `CancelComposition`, `PastePlainText`, `PasteSlice`).
2. **Commit-on-End `CompositionState` (`CMP-001`, `CMP-002`):** `StartComposition` and `UpdateComposition` mutate **only** transient `EditorState.composition` (`0` document mutations, `0` history entries, grapheme-snap exemption on the composing block). `CommitComposition` computes `minimal_common_diff` and commits **one** atomic transaction in **one** undo group.
3. **Conflict Guard & Bounded Remote Queue (`CMP-003`, `CMP-QUEUE-OVERFLOW`):** Local conflicting commands follow `CompositionConflictPolicy` (`RejectWithConflict` -> `CMP-ACTIVE-CONFLICT`, or `AutoCancel`). Remote transactions (`apply_remote`) touching the composing block are queued up to `DEFAULT_MAX_QUEUED_REMOTE_TXS = 128` and flushed in FIFO order upon `CommitComposition` or `CancelComposition` (overflow emits `RemoteQueueOverflow`, cancels composition, and flushes). Mode change to `ReadOnly` or `replace_document` cancels active composition.
4. **Unproven Assumption Recorded Honestly:** Per `spikes/mobile-text-input-{ios,android}/README.md` (`R-01`), physical iOS/Android device runs were not executed on this Linux host; commit-on-end rests on documented platform behavior + React Native Web/JSI conformance suites until hardware sign-off.

## Alternatives Considered

- **Live document mutation on every `UpdateComposition`:** Rejected because intermediate syllables fracture undo history, thrash normalization hooks, and break native IME marked-text underlines.
- **Dropping remote transactions during composition:** Rejected because dropping server-ordered commits desynchronizes the replica.

## Consequences

- **Positive:** Single-step undo for composed words, zero document churn during syllable selection, and deterministic FIFO buffering of remote edits on the composing block.
- **Negative:** Renderers must suspend DOM/native text patching on `composition.block_id` while `composition.active == true`.
- **Trade-offs:** Buffers up to 128 remote transactions on the active block during composition to protect IME session stability.

## When to Revisit

Immediately if physical-device testing (`R-01`) on iOS `UITextView` or Samsung/Gboard Android keyboards reveals an IME requiring a per-platform deviation.

## Related Decisions & Docs

- [Risk Register (`R-01`)](../../../risk-register.md)
- [Phase 02 Specification](../specification.md) | [Verification Report](../verification-report.md)
