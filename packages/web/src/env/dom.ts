/**
 * Browser environment, `ownerDocument` / `defaultView` / `ShadowRoot` resolution, and honest
 * runtime capability detection (`@ravz/web/src/env/dom.ts`).
 *
 * This is the ONLY module in `@ravz/web` permitted to inspect `globalThis` browser globals for
 * feature detection; all surface operations derive strictly from `container.ownerDocument` (`WEB-009`).
 */

/** @public */
export interface WebSurfaceCapabilities {
  readonly inputEventsLevel2: boolean;
  readonly inputEventGetTargetRanges: boolean;
  readonly editContextSupported: boolean;
  readonly cssCustomHighlightSupported: boolean;
  readonly selectionGetComposedRanges: boolean;
  readonly shadowRootHosted: boolean;
  readonly trustedTypesEnforced: boolean;
  readonly visualViewportSupported: boolean;
}

export function isServerEnvironment(): boolean {
  const g = globalThis as unknown as { document?: unknown; window?: unknown };
  return typeof g.document === 'undefined' || typeof g.window === 'undefined';
}

export function getOwnerDocument(node: Node): Document {
  if (node.nodeType === 9) {
    return node as Document;
  }
  if (node.ownerDocument) {
    return node.ownerDocument;
  }
  const fallback = (globalThis as unknown as { document?: Document }).document;
  if (!fallback) {
    throw new Error('WEB-010: No ownerDocument available on container node');
  }
  return fallback;
}

export function getDefaultView(doc: Document): Window | null {
  return doc.defaultView ?? null;
}

export function getContainingShadowRoot(node: Node): ShadowRoot | null {
  if (typeof node.getRootNode !== 'function') return null;
  const root = node.getRootNode();
  // DOCUMENT_FRAGMENT_NODE === 11 with host property indicates ShadowRoot
  if (root && root.nodeType === 11 && 'host' in root) {
    return root as ShadowRoot;
  }
  return null;
}

export function detectWebCapabilities(container: Element): WebSurfaceCapabilities {
  const doc = getOwnerDocument(container);
  const view = getDefaultView(doc) as unknown as Record<string, unknown> | null;
  const shadow = getContainingShadowRoot(container);

  const InputEvCtor = view?.InputEvent as { prototype?: { getTargetRanges?: unknown } } | undefined;
  const SelCtor = view?.Selection as { prototype?: { getComposedRanges?: unknown } } | undefined;
  const CssObj = view?.CSS as { highlights?: unknown } | undefined;

  return Object.freeze({
    inputEventsLevel2: typeof InputEvCtor === 'function',
    inputEventGetTargetRanges: typeof InputEvCtor?.prototype?.getTargetRanges === 'function',
    editContextSupported: typeof view?.EditContext === 'function',
    cssCustomHighlightSupported: Boolean(CssObj && 'highlights' in CssObj),
    selectionGetComposedRanges: typeof SelCtor?.prototype?.getComposedRanges === 'function',
    shadowRootHosted: shadow !== null,
    trustedTypesEnforced: Boolean(view?.trustedTypes),
    visualViewportSupported: Boolean(view?.visualViewport),
  });
}

export function isApplePlatform(doc: Document): boolean {
  const nav = getDefaultView(doc)?.navigator;
  if (!nav) return false;
  const platform = nav.platform ?? '';
  const ua = nav.userAgent ?? '';
  return /Mac|iPhone|iPad|iPod/i.test(platform) || /Mac OS X|iPhone|iPad/i.test(ua);
}
