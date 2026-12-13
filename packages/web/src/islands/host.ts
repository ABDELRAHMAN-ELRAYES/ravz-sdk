/**
 * Non-editable Island Container Host & Isolation Boundary (`@ravz/web/src/islands/host.ts`, §13.2, WEB-005).
 *
 * Manages the lifecycle of `[data-ravz-island]` containers so framework layers (such as `@ravz/react`
 * portals) or vanilla renderers can mount interactive custom views without leaking inner events or
 * DOM mutations into the surface input or foreign-mutation guard pipelines.
 */

import { DOM_CONTRACT_ATTRIBUTES } from '../contract/attributes';
import { cloneNullProtoRecord } from '../security/url-policy';

/** @public */
export interface MountedIslandInstance {
  readonly blockId: string;
  readonly kind: string;
  readonly container: HTMLElement;
  readonly props: Readonly<Record<string, unknown>>;
  readonly editable: boolean;
}

/** @public */
export interface IslandHostAdapter {
  readonly supportedKinds?: ReadonlySet<string> | readonly string[] | undefined;
  readonly onMount?: ((island: MountedIslandInstance) => void | (() => void)) | undefined;
  readonly onUpdate?: ((island: MountedIslandInstance) => void) | undefined;
  readonly onUnmount?: ((blockId: string, container: HTMLElement) => void) | undefined;
}

export interface IslandController {
  isSupported(kind: string): boolean;
  mountOrUpdate(
    blockId: string,
    kind: string,
    container: HTMLElement,
    rawProps: Readonly<Record<string, unknown>>,
    editable: boolean,
  ): void;
  unmount(blockId: string): void;
  getMounted(blockId: string): MountedIslandInstance | undefined;
  getAllMounted(): ReadonlyMap<string, MountedIslandInstance>;
  dispose(): void;
}

/**
 * Returns `true` iff `node` is inside (or is) a `[data-ravz-island]` container (`WEB-005`).
 * Events targeting nodes inside an island's inner mount slot must NOT be translated into surface intents.
 */
export function isInsideIslandBoundary(node: Node | null, surfaceRoot: Element): boolean {
  let cur: Node | null = node;
  while (cur !== null && cur !== surfaceRoot) {
    if (cur.nodeType === 1 && (cur as Element).hasAttribute(DOM_CONTRACT_ATTRIBUTES.island)) {
      return true;
    }
    cur = cur.parentNode;
  }
  return false;
}

export function isDirectIslandElement(node: EventTarget | null): node is HTMLElement {
  return (
    node !== null &&
    typeof (node as Element).nodeType === 'number' &&
    (node as Element).nodeType === 1 &&
    (node as Element).hasAttribute(DOM_CONTRACT_ATTRIBUTES.island)
  );
}

export function createIslandController(
  adapter?: IslandHostAdapter,
  trackPortal?: (label: string) => () => void,
): IslandController {
  const supportedSet = adapter?.supportedKinds
    ? new Set(adapter.supportedKinds)
    : null;
  const mounted = new Map<string, MountedIslandInstance>();
  const cleanups = new Map<string, () => void>();
  const ledgerReleases = new Map<string, () => void>();

  return {
    isSupported(kind: string): boolean {
      if (!adapter) return false;
      if (!supportedSet) return Boolean(adapter.onMount);
      return supportedSet.has(kind);
    },

    mountOrUpdate(
      blockId: string,
      kind: string,
      container: HTMLElement,
      rawProps: Readonly<Record<string, unknown>>,
      editable: boolean,
    ): void {
      const safeProps = Object.freeze(cloneNullProtoRecord(rawProps));
      const existing = mounted.get(blockId);
      const instance: MountedIslandInstance = Object.freeze({
        blockId,
        kind,
        container,
        props: safeProps,
        editable,
      });
      mounted.set(blockId, instance);

      if (existing && existing.container === container) {
        try {
          adapter?.onUpdate?.(instance);
        } catch {
          // Contain host island callback failure so surface stays healthy
        }
        return;
      }

      if (existing) {
        const prevCleanup = cleanups.get(blockId);
        cleanups.delete(blockId);
        try {
          prevCleanup?.();
          adapter?.onUnmount?.(blockId, existing.container);
        } catch {
          // Contain host island cleanup error
        }
      } else if (trackPortal) {
        ledgerReleases.set(blockId, trackPortal(`island:${kind}:${blockId}`));
      }

      try {
        const cleanup = adapter?.onMount?.(instance);
        if (typeof cleanup === 'function') {
          cleanups.set(blockId, cleanup);
        }
      } catch {
        // Contain host island mount error
      }
    },

    unmount(blockId: string): void {
      const existing = mounted.get(blockId);
      if (!existing) return;
      mounted.delete(blockId);
      const cleanup = cleanups.get(blockId);
      cleanups.delete(blockId);
      const release = ledgerReleases.get(blockId);
      ledgerReleases.delete(blockId);
      try {
        cleanup?.();
        adapter?.onUnmount?.(blockId, existing.container);
      } catch {
        // Contain host island unmount error
      } finally {
        release?.();
      }
    },

    getMounted(blockId: string): MountedIslandInstance | undefined {
      return mounted.get(blockId);
    },

    getAllMounted(): ReadonlyMap<string, MountedIslandInstance> {
      return mounted;
    },

    dispose(): void {
      for (const id of Array.from(mounted.keys())) {
        this.unmount(id);
      }
    },
  };
}
