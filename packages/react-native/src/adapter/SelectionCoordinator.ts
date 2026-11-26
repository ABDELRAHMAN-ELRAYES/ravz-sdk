import type { BlockIdString, SelectionInput, SelectionSnapshot } from '../types/wire';

export type WritingDirection = 'ltr' | 'rtl' | 'auto';

/**
 * First-strong bidirectional detector (`specs/input-and-ime.md`) aligned with UAX #9.
 * Covers Arabic, Hebrew, Syriac, Thaana RTL ranges.
 */
export function computeWritingDirection(text: string): WritingDirection {
  for (let i = 0; i < text.length; i++) {
    const code = text.codePointAt(i);
    if (code === undefined) break;
    if (code > 0xffff) i += 1;

    // Strong RTL blocks: Hebrew (0590-05FF), Arabic + Supplement/Presentation (0600-08FF, FB50-FDFF, FE70-FEFF)
    if (
      (code >= 0x0590 && code <= 0x08ff) ||
      (code >= 0xfb1d && code <= 0xfdff) ||
      (code >= 0xfe70 && code <= 0xfeff)
    ) {
      return 'rtl';
    }
    // Strong LTR Latin/Greek/Cyrillic/CJK
    if (
      (code >= 0x0041 && code <= 0x005a) ||
      (code >= 0x0061 && code <= 0x007a) ||
      (code >= 0x00c0 && code <= 0x02af) ||
      (code >= 0x0370 && code <= 0x052f) ||
      (code >= 0x4e00 && code <= 0x9fff)
    ) {
      return 'ltr';
    }
  }
  return 'auto';
}

export interface TextRangeUtf16 {
  readonly start: number;
  readonly end: number;
}

/** Extracts the native UTF-16 TextInput selection coordinates for a specific block, if active. */
export function selectionCoordsForBlock(
  sel: SelectionSnapshot,
  blockId: BlockIdString,
): TextRangeUtf16 | undefined {
  if (sel.kind === 'collapsed' && sel.blockId === blockId) {
    return { start: sel.offsetUtf16, end: sel.offsetUtf16 };
  }
  if (sel.kind === 'textRange' && sel.anchor.blockId === blockId && sel.focus.blockId === blockId) {
    const lo = Math.min(sel.anchor.offsetUtf16, sel.focus.offsetUtf16);
    const hi = Math.max(sel.anchor.offsetUtf16, sel.focus.offsetUtf16);
    return { start: lo, end: hi };
  }
  return undefined;
}

/** Builds a collapsed or intra-block range `SelectionInput` using native UTF-16 offsets. */
export function buildUtf16SelectionInput(
  blockId: BlockIdString,
  startUtf16: number,
  endUtf16: number,
): SelectionInput {
  if (startUtf16 === endUtf16) {
    return { kind: 'collapsed', blockId, offsetUtf16: startUtf16 };
  }
  const direction = startUtf16 <= endUtf16 ? 'forward' : 'backward';
  return {
    kind: 'textRange',
    anchor: { blockId, offsetUtf16: startUtf16 },
    focus: { blockId, offsetUtf16: endUtf16 },
    direction,
  };
}

/** Builds a cross-block UTF-16 range selection payload. */
export function buildCrossBlockSelectionInput(
  anchorBlockId: BlockIdString,
  anchorOffsetUtf16: number,
  focusBlockId: BlockIdString,
  focusOffsetUtf16: number,
  direction: 'forward' | 'backward' = 'forward',
): SelectionInput {
  return {
    kind: 'textRange',
    anchor: { blockId: anchorBlockId, offsetUtf16: anchorOffsetUtf16 },
    focus: { blockId: focusBlockId, offsetUtf16: focusOffsetUtf16 },
    direction,
  };
}
