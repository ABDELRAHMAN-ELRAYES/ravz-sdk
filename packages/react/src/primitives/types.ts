/**
 * Public/Experimental Shared Primitive Types (`@ravz/react/src/primitives/types.ts`).
 */

/** @experimental */
export type FloatingPlacementOption =
  | 'top'
  | 'bottom'
  | 'top-start'
  | 'bottom-start'
  | 'top-end'
  | 'bottom-end';

/** @experimental */
export interface VirtualAnchorRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly left: number;
}
