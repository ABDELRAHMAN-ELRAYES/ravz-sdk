# Spike S-6 — Android Text Input (`spikes/mobile-text-input-android`)

- **Question:** Can Rust remain single source of truth while Android (`EditText` Path A, custom `InputConnection` Path B, Compose `BasicTextField` Path C) handles IME composition, glide typing, Gboard + Samsung Keyboard, RTL, and TalkBack?
- **Hypothesis (H-R):** Path A/C with `INP-002` active-composition lock prevents IME span corruption across Gboard and OEM keyboards without reimplementing Android selection handles.
- **Method:** Manual 17-row behavior checklist executed on >= 2 physical Android devices (mid/low-end) with >= 2 keyboard apps (Gboard + Samsung/OEM), recording OS version, device model, and keyboard version.
- **Pass/Fail Criteria:** Every `must` row is Pass or Partial with acceptable workaround across tested keyboards.
- **Time Box:** 3 days.
- **Environment Needs:** Android NDK r26+, JDK 17, physical Android devices.
- **Status:** Not executed in this environment (no Android NDK, SDK platforms, JDK 17, or attached devices).
