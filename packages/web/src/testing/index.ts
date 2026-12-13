/**
 * Non-public `@ravz/web/testing` entrypoint (`§3.2 Rule 10`, `§14.1`).
 *
 * Excluded from `stable` and `experimental` public API tiers and tree-shaken from `"."` builds.
 */

import { RavzError, type RavzCoreEditor } from '@ravz/core';
import { createLiveAnnouncer } from '../a11y/semantics';
import { resolveMessageCatalog } from '../a11y/messages';
import { createIslandController, type IslandHostAdapter } from '../islands/host';
import { DomRenderer } from '../renderer/dom-renderer';
import { mapDomPointNaiveOracle } from '../selection/mapping';
import {
  createSurface,
  type InternalSurfaceLedgerHook,
  type Surface,
  type SurfaceOptions,
} from '../surface/surface';

export { createPseudoLocaleMessages } from '../a11y/messages';
export { DomRenderer } from '../renderer/dom-renderer';
export { mapDomPointNaiveOracle } from '../selection/mapping';
export type { InternalSurfaceLedgerHook };

export function createSurfaceWithLedger(
  container: HTMLElement,
  options: SurfaceOptions,
  ledger: InternalSurfaceLedgerHook,
): Surface {
  return createSurface(container, options, ledger);
}

/**
 * Verifies `WEB-001`: compares the live surface's canonical DOM structure against a fresh
 * full-tree build of `editor.store.getSnapshot().renderTree` outside active IME composition.
 */
export function assertSurfaceDomConsistent(
  surface: Surface,
  editor: RavzCoreEditor,
  serializeFn: (el: Element) => string,
  islandHost?: IslandHostAdapter,
): void {
  if (surface.element.getAttribute('data-ravz-composing') === 'true') {
    return;
  }
  const snap = editor.store.getSnapshot();
  if (!snap.renderTree) return;

  const doc = surface.element.ownerDocument;
  const oracleRoot = doc.createElement('div');
  for (const attr of surface.element.getAttributeNames()) {
    if (attr === 'style') continue;
    const val = surface.element.getAttribute(attr);
    if (val !== null) oracleRoot.setAttribute(attr, val);
  }
  const announcer = createLiveAnnouncer(oracleRoot, doc);
  const islands = createIslandController(islandHost);
  const oracleRenderer = new DomRenderer({
    doc,
    rootEl: oracleRoot,
    messages: resolveMessageCatalog(),
    islands,
  });
  oracleRenderer.applyReset(snap.renderTree);
  const selIds =
    snap.selection.kind === 'blocks' && Array.isArray(snap.selection.blockIds)
      ? (snap.selection.blockIds as readonly string[])
      : [];
  oracleRenderer.setNodeSelectionBlocks(selIds);

  const actualSerialized = serializeFn(surface.element);
  const expectedSerialized = serializeFn(oracleRoot);

  islands.dispose();
  announcer.dispose();

  if (actualSerialized !== expectedSerialized) {
    throw new RavzError(
      'WEB-001',
      'internal',
      `WEB-001: Live surface DOM diverged from fresh RenderTree projection.\nActual:   ${actualSerialized}\nExpected: ${expectedSerialized}`,
    );
  }
}
