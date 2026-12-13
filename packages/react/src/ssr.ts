/**
 * SSR, Hydration & Isomorphic Effect Helpers (`@ravz/react/src/ssr.ts`, §9.7, ADR-W06).
 *
 * Importing `@ravz/react` in Node.js / Edge / RSC environments without `window` or `document`
 * executes zero side effects and returns deterministic immutable server snapshots.
 */

import { useEffect, useLayoutEffect } from 'react';
import type { CoreSnapshot } from '@ravz/core';

/** @public */
export function isServerRenderEnvironment(): boolean {
  return typeof window === 'undefined' || typeof document === 'undefined';
}

export const useIsomorphicLayoutEffect: typeof useEffect = isServerRenderEnvironment()
  ? useEffect
  : useLayoutEffect;

/**
 * Referentially stable server snapshot returned by `getServerSnapshot` during `renderToString`
 * and initial `hydrateRoot` pass (`ADR-W06`).
 * @public
 */
export const SERVER_IDLE_CORE_SNAPSHOT: CoreSnapshot = Object.freeze({
  epoch: '0',
  seq: '0',
  revision: '0',
  renderTree: null,
  decorations: Object.freeze([]),
  lastEvents: Object.freeze([]),
  selection: Object.freeze({ kind: 'none' }),
  mode: 'editable',
  capabilities: Object.freeze({}),
  metadata: Object.freeze({}),
  composition: null,
  history: Object.freeze({
    canUndo: false,
    canRedo: false,
    undoDepth: 0,
    redoDepth: 0,
  }),
  requiresResync: false,
});

export function isDevelopmentMode(): boolean {
  const g = globalThis as unknown as {
    process?: { env?: { NODE_ENV?: string } };
    __RAVZ_DEV__?: boolean;
  };
  if (typeof g.__RAVZ_DEV__ === 'boolean') return g.__RAVZ_DEV__;
  return g.process?.env?.NODE_ENV !== 'production';
}
