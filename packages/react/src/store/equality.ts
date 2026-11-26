import type {
  CompositionSnapshot,
  MarkSnapshot,
  SelectionSnapshot,
  ToolbarSnapshot,
} from '../types/wire';

export function marksEqual(a: readonly MarkSnapshot[], b: readonly MarkSnapshot[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    const ma = a[i]!;
    const mb = b[i]!;
    if (ma.type !== mb.type) return false;
    if (ma.type === 'link' && mb.type === 'link') {
      if (ma.href !== mb.href || ma.title !== mb.title) return false;
    } else if (
      (ma.type === 'textColor' && mb.type === 'textColor' && ma.color !== mb.color) ||
      (ma.type === 'highlight' && mb.type === 'highlight' && ma.color !== mb.color)
    ) {
      return false;
    }
  }
  return true;
}

export function selectionsEqual(a: SelectionSnapshot, b: SelectionSnapshot): boolean {
  if (a === b) return true;
  if (a.kind !== b.kind) return false;
  if (a.kind === 'none') return true;
  if (a.kind === 'collapsed' && b.kind === 'collapsed') {
    return (
      a.blockId === b.blockId &&
      a.offsetUtf8 === b.offsetUtf8 &&
      a.offsetUtf16 === b.offsetUtf16
    );
  }
  if (a.kind === 'textRange' && b.kind === 'textRange') {
    return (
      a.direction === b.direction &&
      a.anchor.blockId === b.anchor.blockId &&
      a.anchor.offsetUtf8 === b.anchor.offsetUtf8 &&
      a.anchor.offsetUtf16 === b.anchor.offsetUtf16 &&
      a.focus.blockId === b.focus.blockId &&
      a.focus.offsetUtf8 === b.focus.offsetUtf8 &&
      a.focus.offsetUtf16 === b.focus.offsetUtf16
    );
  }
  if (a.kind === 'block' && b.kind === 'block') {
    if (a.blockIds.length !== b.blockIds.length) return false;
    for (let i = 0; i < a.blockIds.length; i++) {
      if (a.blockIds[i] !== b.blockIds[i]) return false;
    }
    return true;
  }
  return false;
}

export function toolbarsEqual(a: ToolbarSnapshot, b: ToolbarSnapshot): boolean {
  if (a === b) return true;
  return (
    a.mode === b.mode &&
    a.canUndo === b.canUndo &&
    a.canRedo === b.canRedo &&
    a.undoLen === b.undoLen &&
    a.redoLen === b.redoLen &&
    marksEqual(a.activeMarks, b.activeMarks) &&
    marksEqual(a.partialMarks ?? [], b.partialMarks ?? [])
  );
}

export function compositionsEqual(
  a: CompositionSnapshot | null,
  b: CompositionSnapshot | null,
): boolean {
  if (a === b) return true;
  if (a === null || b === null) return false;
  return (
    a.blockId === b.blockId &&
    a.rangeStartUtf8 === b.rangeStartUtf8 &&
    a.rangeStartUtf16 === b.rangeStartUtf16 &&
    a.composingText === b.composingText &&
    a.selectionUtf16 === b.selectionUtf16
  );
}
