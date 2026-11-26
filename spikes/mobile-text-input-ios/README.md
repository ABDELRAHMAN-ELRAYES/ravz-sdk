# Spike S-5 — iOS Text Input (`spikes/mobile-text-input-ios`)

- **Question:** Can Rust remain single source of truth while UIKit (`UITextView` Path A vs `UITextInput` Path B) handles IME marked text, selection handles, autocorrect, RTL, and VoiceOver?
- **Hypothesis (H-R):** Path A (`UITextView` with composition lock `INP-002` + loop-guarded UTF-16 selection sync `INP-003`) satisfies all 13 `must` behaviors without reimplementing Apple text layout or loupe/handles.
- **Method:** Manual 17-row behavior checklist (13 `must` rows: Latin fast typing, autocorrect, hardware keyboard, Japanese/Chinese IME, Arabic RTL/BiDi, ZWJ Emoji grapheme delete, selection handles/loupe, paste interception, system undo conflict, remote edit during composition, VoiceOver) executed across >= 3 trials on physical iOS device.
- **Pass/Fail Criteria:** Every `must` row is Pass or Partial with acceptable workaround.
- **Time Box:** 3 days.
- **Environment Needs:** macOS, Xcode 15+, physical iPhone running iOS 16+.
- **Status:** Not executed in this environment (Linux host; no macOS/Xcode/iOS hardware).
