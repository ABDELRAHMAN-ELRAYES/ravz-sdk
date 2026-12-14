/**
 * Deterministic Per-Document LIFO Escape Dismissal Stack
 * (`@ravz/react/src/primitives/internal/escape-stack.ts`).
 *
 * Ensures pressing `Escape` from anywhere (even when focus sits in a nested search input,
 * color swatch, or outside the modal content) closes ONLY the topmost open overlay layer.
 */

interface EscapeEntry {
  readonly id: number;
  readonly onEscape: () => void;
}

interface DocEscapeState {
  readonly stack: EscapeEntry[];
  readonly listener: (ev: KeyboardEvent) => void;
}

const docStates = new WeakMap<Document, DocEscapeState>();
let nextEntryId = 1;

export function registerEscapeLayer(doc: Document | null | undefined, onEscape: () => void): () => void {
  if (!doc) return () => {};
  let state = docStates.get(doc);
  if (!state) {
    const stack: EscapeEntry[] = [];
    const listener = (ev: KeyboardEvent): void => {
      if (ev.key !== 'Escape' || ev.isComposing || stack.length === 0) return;
      const top = stack[stack.length - 1];
      if (!top) return;
      ev.preventDefault();
      ev.stopPropagation();
      top.onEscape();
    };
    state = { stack, listener };
    docStates.set(doc, state);
    doc.addEventListener('keydown', listener, true);
  }

  const entry: EscapeEntry = { id: nextEntryId++, onEscape };
  state.stack.push(entry);

  return () => {
    const cur = docStates.get(doc);
    if (!cur) return;
    const idx = cur.stack.findIndex((e) => e.id === entry.id);
    if (idx !== -1) cur.stack.splice(idx, 1);
    if (cur.stack.length === 0) {
      doc.removeEventListener('keydown', cur.listener, true);
      docStates.delete(doc);
    }
  };
}
