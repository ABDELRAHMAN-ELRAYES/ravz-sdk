import type { BlockIdString, DeleteUnitName } from './primitives';
import type { DocumentSliceWire, WireSegmentInput } from './slice';

export type InputIntentInput =
  | { type: 'InsertText'; text: string }
  | {
      type: 'ReplaceRange';
      blockId: BlockIdString;
      startUtf16: number;
      endUtf16: number;
      text: string;
    }
  | { type: 'DeleteBackward'; unit?: DeleteUnitName }
  | { type: 'DeleteForward'; unit?: DeleteUnitName }
  | { type: 'InsertParagraph' }
  | { type: 'InsertHardBreak' }
  | { type: 'StartComposition'; blockId: BlockIdString; offsetUtf16: number }
  | { type: 'UpdateComposition'; text: string; selectionUtf16: number }
  | { type: 'CommitComposition'; finalText: string }
  | { type: 'CancelComposition' }
  | { type: 'PastePlainText'; text: string }
  | { type: 'PasteSlice'; slice: DocumentSliceWire };

export type SelectionInput =
  | { kind: 'none' }
  | { kind: 'collapsed'; blockId: BlockIdString; offsetUtf16: number }
  | { kind: 'collapsed'; blockId: BlockIdString; offsetUtf8: number }
  | {
      kind: 'textRange';
      anchor: { blockId: BlockIdString; offsetUtf16?: number; offsetUtf8?: number };
      focus: { blockId: BlockIdString; offsetUtf16?: number; offsetUtf8?: number };
      direction?: 'forward' | 'backward';
    }
  | { kind: 'block'; blockIds: BlockIdString[] };
