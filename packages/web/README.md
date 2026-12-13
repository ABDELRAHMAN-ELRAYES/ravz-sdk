# `@ravz/web`

Framework-free browser DOM adapter for the Ravz SDK (`@ravz/core`).

- **Zero UI framework dependency:** Never imports React or any framework.
- **Zero shipped CSS:** Applies only the documented functional CSSOM styles required for editing behavior; exposes semantic elements, ARIA attributes, and `data-ravz-*` attributes for styling layers.
- **Engine-authoritative projection:** Projects `RenderTree` and incremental `PatchOp`s to DOM, translates native input/composition/selection/clipboard/drop signals into `@ravz/core` intents, and repairs unexpected foreign DOM mutations.
