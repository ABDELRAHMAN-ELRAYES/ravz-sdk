import type { MarkSnapshot, PropertyValueJson } from './primitives';

export type WireSegmentInput =
  | { kind: 'text'; text: string; marks: MarkSnapshot[] }
  | { kind: 'hard_break' }
  | {
      kind: 'inline_node';
      nodeType: string;
      attrs: Record<string, boolean | number | string>;
      marks: MarkSnapshot[];
    };

export interface SliceNodeWire {
  blockType: string;
  properties: Record<string, PropertyValueJson>;
  content: WireSegmentInput[];
  children: SliceNodeWire[];
}

export interface DocumentSliceWire {
  nodes: SliceNodeWire[];
}
