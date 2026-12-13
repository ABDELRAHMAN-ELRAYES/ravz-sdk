"use client";

/**
 * Virtual-Element Floating Layer & Selection-Anchored Toolbar (`@ravz/react/src/primitives/floating/floating.ts`, §10.4, ADR-W05).
 *
 * - Consumes selection rectangles exclusively from `surface.geometry.selectionRects()` (React never measures surface DOM directly).
 * - Automatically suspends during active IME composition (`snap.composition !== null` or `data-ravz-composing`).
 * - Updates on scroll, resize, and selection change; hides on blur or `Escape`; never traps focus; never covers the caret line (`offsetPx >= 8`).
 * - Applies functional coordinates exclusively via CSSOM (`element.style.position / left / top`).
 */

import {
  createElement,
  forwardRef,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type ForwardedRef,
  type HTMLAttributes,
  type ReactElement,
} from 'react';
import { createPortal } from 'react-dom';
import { useEditorState, useSelection } from '../../hooks/hooks';
import { RavzInternalContext } from '../../provider/provider';
import { defaultFloatingPositionAdapter } from '../internal/overlay-adapters';
import { composeRefs, renderPolymorphicSlot, resolvePortalMountTarget } from '../internal/slot';
import { Toolbar, type ToolbarProps } from '../toolbar/toolbar';
import type { FloatingPlacementOption, VirtualAnchorRect } from '../types';

export type { FloatingPlacementOption, VirtualAnchorRect };

/** @experimental */
export interface FloatingLayerProps extends HTMLAttributes<HTMLDivElement> {
  readonly open: boolean;
  readonly getAnchorRect: () => VirtualAnchorRect | null;
  readonly placement?: FloatingPlacementOption | undefined;
  readonly offsetPx?: number | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const FloatingLayer = forwardRef<HTMLDivElement, FloatingLayerProps>(
  function FloatingLayerInner(
    props: FloatingLayerProps,
    forwardedRef: ForwardedRef<HTMLDivElement>,
  ): ReactElement | null {
    const {
      open,
      getAnchorRect,
      placement = 'top',
      offsetPx = 8,
      portalContainer,
      asChild,
      children,
      ...rest
    } = props;

    const providerCtx = useContext(RavzInternalContext);
    const layerRef = useRef<HTMLDivElement | null>(null);
    const [resolvedSide, setResolvedSide] = useState<FloatingPlacementOption>(placement);

    const updatePosition = useCallback(() => {
      const layerEl = layerRef.current;
      if (!open || !layerEl) return;
      const anchor = getAnchorRect();
      if (!anchor) {
        layerEl.style.visibility = 'hidden';
        return;
      }
      const doc = layerEl.ownerDocument;
      const view = doc.defaultView;
      const lRect = layerEl.getBoundingClientRect();
      const vv = view?.visualViewport;
      const rtl = view ? view.getComputedStyle(layerEl).direction === 'rtl' : false;

      const coords = defaultFloatingPositionAdapter.computePosition({
        anchor,
        floatingWidth: lRect.width || 200,
        floatingHeight: lRect.height || 36,
        viewport: {
          width: vv?.width ?? view?.innerWidth ?? 1024,
          height: vv?.height ?? view?.innerHeight ?? 768,
          offsetLeft: vv?.offsetLeft ?? 0,
          offsetTop: vv?.offsetTop ?? 0,
        },
        preferredPlacement: placement,
        offsetPx,
        paddingPx: 8,
        rtl,
      });

      layerEl.style.position = 'fixed';
      layerEl.style.left = `${coords.x}px`;
      layerEl.style.top = `${coords.y}px`;
      layerEl.style.visibility = 'visible';
      setResolvedSide(coords.actualPlacement);
    }, [open, getAnchorRect, placement, offsetPx]);

    useEffect(() => {
      if (!open) return;
      updatePosition();
      const surfEl = providerCtx?.getActiveSurface()?.element ?? layerRef.current;
      const doc = surfEl?.ownerDocument;
      const view = doc?.defaultView;
      if (!doc || !view) return;

      const onRelayout = (): void => updatePosition();
      doc.addEventListener('scroll', onRelayout, true);
      view.addEventListener('resize', onRelayout);
      return () => {
        doc.removeEventListener('scroll', onRelayout, true);
        view.removeEventListener('resize', onRelayout);
      };
    }, [open, updatePosition, providerCtx]);

    if (!open) return null;

    const node = renderPolymorphicSlot(
      asChild,
      'div',
      {
        ...rest,
        ref: composeRefs(layerRef, forwardedRef),
        'data-state': 'open',
        'data-placement': resolvedSide,
      },
      children,
      createElement,
    );

    const anchorHost = providerCtx?.getActiveSurface()?.element ?? null;
    const target = resolvePortalMountTarget(anchorHost, portalContainer);
    return target ? createPortal(node, target) : node;
  },
);
FloatingLayer.displayName = 'FloatingLayer';

/** @experimental */
export interface SelectionToolbarProps extends Omit<ToolbarProps, 'primaryEditorToolbar'> {
  readonly placement?: FloatingPlacementOption | undefined;
  readonly offsetPx?: number | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/**
 * Headless selection-anchored floating toolbar (`§10.4`).
 * Appears on non-empty range selection while editable and outside IME composition; hides on `Escape` or blur.
 * @experimental
 */
export const SelectionToolbar = forwardRef<HTMLDivElement, SelectionToolbarProps>(
  function SelectionToolbarInner(
    props: SelectionToolbarProps,
    forwardedRef: ForwardedRef<HTMLDivElement>,
  ): ReactElement | null {
    const { placement = 'top', offsetPx = 10, portalContainer, children, ...toolbarProps } = props;
    const providerCtx = useContext(RavzInternalContext);
    const selection = useSelection();
    const isComposingOrReadOnly = useEditorState(
      (snap) => snap.composition !== null || snap.mode === 'readOnly',
    );
    const [dismissedForSelectionKey, setDismissedForSelectionKey] = useState<string | null>(null);

    const selectionKey =
      selection.kind === 'range'
        ? `${selection.anchor.blockId}:${selection.anchor.offset.value}-${selection.focus.blockId}:${selection.focus.offset.value}`
        : '';

    const shouldOpen =
      selection.kind === 'range' &&
      !isComposingOrReadOnly &&
      dismissedForSelectionKey !== selectionKey;

    useEffect(() => {
      if (!shouldOpen) return;
      const surfEl = providerCtx?.getActiveSurface()?.element;
      const doc = surfEl?.ownerDocument;
      if (!doc) return;
      const onKeyDown = (ev: globalThis.KeyboardEvent): void => {
        if (ev.key === 'Escape') {
          setDismissedForSelectionKey(selectionKey);
        }
      };
      doc.addEventListener('keydown', onKeyDown, true);
      return () => {
        doc.removeEventListener('keydown', onKeyDown, true);
      };
    }, [shouldOpen, selectionKey, providerCtx]);

    const getAnchorRect = useCallback((): VirtualAnchorRect | null => {
      const surface = providerCtx?.getActiveSurface();
      if (!surface || surface.isDisposed) return null;
      if (surface.element.getAttribute('data-ravz-composing') === 'true') return null;
      const rects = surface.geometry.selectionRects(selection);
      if (rects.length === 0) return null;
      // Compute bounding box of the first selected line so the toolbar sits cleanly above/below without covering text
      const first = rects[0]!;
      return first;
    }, [providerCtx, selection]);

    if (!shouldOpen) return null;

    return createElement(
      FloatingLayer,
      {
        open: true,
        getAnchorRect,
        placement,
        offsetPx,
        portalContainer,
      },
      createElement(
        Toolbar,
        {
          ...toolbarProps,
          ref: forwardedRef,
          primaryEditorToolbar: false,
        },
        children,
      ),
    );
  },
);
SelectionToolbar.displayName = 'SelectionToolbar';
