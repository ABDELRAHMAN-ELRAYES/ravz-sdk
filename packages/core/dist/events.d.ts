/**
 * Event stream state projection helpers (`@ravz/core/events.ts`, §8, BND-004).
 */
import type { BoundaryEventWire, EditorMode, SliceFlags, StateSlicesWire } from './generated/protocol.js';
export interface RenderRunMirror {
    readonly text: string;
    readonly styles: readonly unknown[];
    readonly link: unknown;
    readonly atom: unknown;
    readonly hardBreak: boolean;
}
export interface RenderBlockMirror {
    readonly id: number | string;
    readonly kind: string;
    readonly role: string;
    readonly editable: boolean;
    readonly attrs: Record<string, unknown>;
    readonly content: {
        readonly mode?: string;
        readonly runs?: readonly RenderRunMirror[];
        readonly [k: string]: unknown;
    };
    readonly children: readonly RenderBlockMirror[];
    readonly [key: string]: unknown;
}
export interface RenderTreeMirror {
    readonly epoch: number | string;
    readonly context: Record<string, unknown>;
    readonly root: readonly RenderBlockMirror[];
}
export interface CoreSnapshot {
    readonly epoch: string;
    readonly seq: string;
    readonly revision: string;
    readonly renderTree: RenderTreeMirror | null;
    readonly selection: Readonly<Record<string, unknown>>;
    readonly mode: EditorMode;
    readonly capabilities: Readonly<Record<string, unknown>>;
    readonly metadata: Readonly<Record<string, unknown>>;
    readonly composition: Readonly<Record<string, unknown>> | null;
    readonly history: Readonly<{
        canUndo: boolean;
        canRedo: boolean;
        undoDepth: number;
        redoDepth: number;
    }>;
    readonly requiresResync: boolean;
}
export type SliceKey = keyof SliceFlags | 'document';
export declare function createInitialSnapshot(initialEvent: BoundaryEventWire): CoreSnapshot;
export declare function applyBatchEventsAndSlices(prev: CoreSnapshot, events: readonly BoundaryEventWire[], slices: StateSlicesWire, flags: SliceFlags): {
    next: CoreSnapshot;
    documentChanged: boolean;
};
