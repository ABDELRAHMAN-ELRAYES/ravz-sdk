"use client";

/**
 * Non-public `@ravz/react/testing` entrypoint (`§3.2 Rule 10`, `§14.1`).
 *
 * Excluded from `stable` and `experimental` public API tiers and tree-shaken from `"."` production builds.
 */

import { createElement, useMemo, type ReactElement, type ReactNode } from 'react';
import type { SurfaceOptions } from '@ravz/web';
import { createSurfaceWithLedger, type InternalSurfaceLedgerHook } from '@ravz/web/testing';
import { verifyOverlayAdapterSwapContract } from '../primitives/conformance';
import { RavzLedgerTestingContext, type ReactLedgerTestHooks } from '../provider/provider';

export { verifyOverlayAdapterSwapContract };

export interface FullTestLedgerHook extends InternalSurfaceLedgerHook {
  acquire(
    category: 'listener' | 'observer' | 'timer' | 'raf' | 'surface' | 'editor' | 'portal' | 'announcer',
    label: string,
  ): () => void;
}

export function RavzLedgerTestHarness(props: {
  readonly ledger: FullTestLedgerHook;
  readonly children?: ReactNode;
}): ReactElement {
  const hooks = useMemo<ReactLedgerTestHooks>(
    () => ({
      acquireEditor: (label: string) => props.ledger.acquire('editor', label),
      mountSurface: (container: HTMLElement, options: SurfaceOptions) =>
        createSurfaceWithLedger(container, options, props.ledger),
    }),
    [props.ledger],
  );
  return createElement(RavzLedgerTestingContext.Provider, { value: hooks }, props.children);
}
