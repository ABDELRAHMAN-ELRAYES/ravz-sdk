"use client";

/**
 * Shared Headless Component Conventions: `asChild` Slot, Ref Composition, Event Composition,
 * and `ownerDocument` Portal Container Resolution (`@ravz/react/src/primitives/internal/slot.ts`, §10.6, ADR-W11).
 */

import {
  cloneElement,
  isValidElement,
  useState,
  type ForwardedRef,
  type ReactElement,
  type ReactNode,
  type Ref,
  type SyntheticEvent,
} from 'react';

export function assignRef<T>(ref: Ref<T> | ForwardedRef<T> | undefined, value: T | null): void {
  if (typeof ref === 'function') {
    ref(value);
  } else if (ref && typeof ref === 'object') {
    (ref as { current: T | null }).current = value;
  }
}

export function composeRefs<T>(...refs: Array<Ref<T> | ForwardedRef<T> | undefined>): (node: T | null) => void {
  return (node: T | null) => {
    for (const r of refs) {
      assignRef(r, node);
    }
  };
}

export function composeEventHandlers<E extends SyntheticEvent<any>>(
  consumerHandler: ((event: E) => void) | undefined,
  internalHandler: (event: E) => void,
): (event: E) => void {
  return (event: E) => {
    consumerHandler?.(event);
    if (!event.defaultPrevented) {
      internalHandler(event);
    }
  };
}

export function renderPolymorphicSlot(
  asChild: boolean | undefined,
  defaultTag: string,
  slotProps: Record<string, unknown>,
  children: ReactNode,
  createElementFn: (type: any, props: Record<string, unknown>, ...kids: ReactNode[]) => ReactElement,
): ReactElement {
  if (asChild && isValidElement(children)) {
    const childProps = (children.props ?? {}) as Record<string, unknown>;
    const merged: Record<string, unknown> = { ...slotProps, ...childProps };

    for (const key of Object.keys(slotProps)) {
      if (key.startsWith('on') && typeof slotProps[key] === 'function' && typeof childProps[key] === 'function') {
        const slotFn = slotProps[key] as (ev: SyntheticEvent) => void;
        const childFn = childProps[key] as (ev: SyntheticEvent) => void;
        merged[key] = (ev: SyntheticEvent) => {
          childFn(ev);
          if (!ev.defaultPrevented) slotFn(ev);
        };
      }
    }

    const childRef = (children as unknown as { ref?: Ref<unknown> }).ref;
    if (slotProps.ref || childRef) {
      merged.ref = composeRefs(slotProps.ref as Ref<unknown>, childRef);
    }
    return cloneElement(children, merged);
  }

  return createElementFn(defaultTag, slotProps, children);
}

export function resolveOwnerDocFromElement(el: Element | null): Document | null {
  if (!el) return null;
  return el.ownerDocument ?? null;
}

export function resolvePortalMountTarget(
  anchorEl: Element | null,
  explicitContainer?: Element | DocumentFragment | null,
): Element | DocumentFragment | null {
  if (explicitContainer) return explicitContainer;
  if (!anchorEl) return null;
  const root = typeof anchorEl.getRootNode === 'function' ? anchorEl.getRootNode() : null;
  if (root && root.nodeType === 11 && 'host' in root) {
    return root as ShadowRoot;
  }
  return anchorEl.ownerDocument?.body ?? null;
}

export function useFocusVisibleState(): {
  readonly isFocusVisible: boolean;
  readonly onFocusTrack: (ev: { readonly currentTarget: Element }) => void;
  readonly onBlurTrack: () => void;
} {
  const [visible, setVisible] = useState(false);
  return {
    isFocusVisible: visible,
    onFocusTrack(ev) {
      let matchesFocusVisible = true;
      try {
        if (typeof ev.currentTarget.matches === 'function') {
          matchesFocusVisible = ev.currentTarget.matches(':focus-visible');
        }
      } catch {
        matchesFocusVisible = true;
      }
      setVisible(matchesFocusVisible);
    },
    onBlurTrack() {
      setVisible(false);
    },
  };
}
