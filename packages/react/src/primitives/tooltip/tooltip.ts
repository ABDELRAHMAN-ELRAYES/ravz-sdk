"use client";

/**
 * Headless Supplementary Tooltip Primitives (`@ravz/react/src/primitives/tooltip/tooltip.ts`, §10.2.9, §10.3).
 *
 * Uses `aria-describedby` so the tooltip is strictly supplementary — the trigger's accessible name
 * (`aria-label` or visible text) never depends on the tooltip being open.
 */

import {
  createContext,
  createElement,
  forwardRef,
  useContext,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type ForwardedRef,
  type HTMLAttributes,
  type ReactElement,
  type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';
import { defaultFloatingPositionAdapter } from '../internal/overlay-adapters';
import type { FloatingPlacementOption } from '../types';
import {
  composeEventHandlers,
  composeRefs,
  renderPolymorphicSlot,
  resolvePortalMountTarget,
} from '../internal/slot';

interface TooltipContextValue {
  readonly open: boolean;
  readonly setOpen: (v: boolean) => void;
  readonly tooltipId: string;
  readonly triggerRef: { current: HTMLElement | null };
}

const TooltipContext = createContext<TooltipContextValue | null>(null);

/** @experimental */
export interface TooltipProps {
  readonly open?: boolean | undefined;
  readonly defaultOpen?: boolean | undefined;
  readonly onOpenChange?: ((open: boolean) => void) | undefined;
  readonly children?: ReactNode | undefined;
}

/** @experimental */
export function Tooltip(props: TooltipProps): ReactElement {
  const [uncontrolled, setUncontrolled] = useState(Boolean(props.defaultOpen));
  const isControlled = props.open !== undefined;
  const open = isControlled ? Boolean(props.open) : uncontrolled;
  const tooltipId = useId();
  const triggerRef = useRef<HTMLElement | null>(null);

  const setOpen = (next: boolean): void => {
    if (!isControlled) setUncontrolled(next);
    props.onOpenChange?.(next);
  };

  const ctx = useMemo<TooltipContextValue>(
    () => ({ open, setOpen, tooltipId, triggerRef }),
    [open, tooltipId],
  );

  return createElement(TooltipContext.Provider, { value: ctx }, props.children);
}

/** @experimental */
export interface TooltipTriggerProps extends HTMLAttributes<HTMLElement> {
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const TooltipTrigger = forwardRef<HTMLElement, TooltipTriggerProps>(
  function TooltipTriggerInner(
    props: TooltipTriggerProps,
    forwardedRef: ForwardedRef<HTMLElement>,
  ): ReactElement {
    const ctx = useContext(TooltipContext);
    if (!ctx) throw new Error('<TooltipTrigger /> must be used inside <Tooltip>');
    const { asChild = true, children, onMouseEnter, onMouseLeave, onFocus, onBlur, onKeyDown, ...rest } = props;

    return renderPolymorphicSlot(
      asChild,
      'span',
      {
        ...rest,
        ref: composeRefs(ctx.triggerRef, forwardedRef),
        ...(ctx.open ? { 'aria-describedby': ctx.tooltipId } : {}),
        'data-state': ctx.open ? 'open' : 'closed',
        onMouseEnter: composeEventHandlers(onMouseEnter, () => ctx.setOpen(true)),
        onMouseLeave: composeEventHandlers(onMouseLeave, () => ctx.setOpen(false)),
        onFocus: composeEventHandlers(onFocus, () => ctx.setOpen(true)),
        onBlur: composeEventHandlers(onBlur, () => ctx.setOpen(false)),
        onKeyDown: composeEventHandlers(onKeyDown, (ev) => {
          if (ev.key === 'Escape' && ctx.open) {
            ev.stopPropagation();
            ctx.setOpen(false);
          }
        }),
      },
      children,
      createElement,
    );
  },
);
TooltipTrigger.displayName = 'TooltipTrigger';

/** @experimental */
export interface TooltipContentProps extends HTMLAttributes<HTMLDivElement> {
  readonly placement?: FloatingPlacementOption | undefined;
  readonly offsetPx?: number | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const TooltipContent = forwardRef<HTMLDivElement, TooltipContentProps>(
  function TooltipContentInner(
    props: TooltipContentProps,
    forwardedRef: ForwardedRef<HTMLDivElement>,
  ): ReactElement | null {
    const ctx = useContext(TooltipContext);
    if (!ctx) throw new Error('<TooltipContent /> must be used inside <Tooltip>');
    const { placement = 'top', offsetPx = 6, portalContainer, asChild, children, ...rest } = props;
    const tipRef = useRef<HTMLDivElement | null>(null);

    useEffect(() => {
      if (!ctx.open) return;
      const tipEl = tipRef.current;
      const trigEl = ctx.triggerRef.current;
      if (!tipEl || !trigEl) return;
      const doc = trigEl.ownerDocument;
      const view = doc.defaultView;
      const coords = defaultFloatingPositionAdapter.computePosition({
        anchor: trigEl.getBoundingClientRect(),
        floatingWidth: tipEl.getBoundingClientRect().width || 120,
        floatingHeight: tipEl.getBoundingClientRect().height || 28,
        viewport: {
          width: view?.innerWidth ?? 1024,
          height: view?.innerHeight ?? 768,
          offsetLeft: 0,
          offsetTop: 0,
        },
        preferredPlacement: placement,
        offsetPx,
        paddingPx: 6,
        rtl: view ? view.getComputedStyle(trigEl).direction === 'rtl' : false,
      });
      tipEl.style.position = 'fixed';
      tipEl.style.left = `${coords.x}px`;
      tipEl.style.top = `${coords.y}px`;
      tipEl.style.pointerEvents = 'none';
    }, [ctx.open, placement, offsetPx]);

    if (!ctx.open) return null;

    const node = renderPolymorphicSlot(
      asChild,
      'div',
      {
        ...rest,
        id: rest.id ?? ctx.tooltipId,
        ref: composeRefs(tipRef, forwardedRef),
        role: 'tooltip',
        'data-state': 'open',
      },
      children,
      createElement,
    );

    const target = resolvePortalMountTarget(ctx.triggerRef.current, portalContainer);
    return target ? createPortal(node, target) : node;
  },
);
TooltipContent.displayName = 'TooltipContent';
