"use client";

/**
 * Headless WAI-ARIA Menu Primitives over Swappable Internal Adapter (`@ravz/react/src/primitives/menu/menu.ts`, §10.3, ADR-W05).
 */

import {
  createContext,
  createElement,
  forwardRef,
  useCallback,
  useContext,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type ForwardedRef,
  type HTMLAttributes,
  type KeyboardEvent,
  type MouseEvent,
  type ReactElement,
  type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';
import {
  defaultFloatingPositionAdapter,
  defaultMenuKeyboardAdapter,
} from '../internal/overlay-adapters';
import { registerEscapeLayer } from '../internal/escape-stack';
import type { FloatingPlacementOption } from '../types';
import {
  composeEventHandlers,
  composeRefs,
  renderPolymorphicSlot,
  resolvePortalMountTarget,
} from '../internal/slot';

interface RegisteredMenuItem {
  readonly id: string;
  readonly getElement: () => HTMLElement | null;
  readonly isDisabled: () => boolean;
  readonly getLabel: () => string;
}

interface MenuInternalContextValue {
  readonly open: boolean;
  readonly setOpen: (next: boolean, restoreTriggerFocus?: boolean) => void;
  readonly triggerId: string;
  readonly contentId: string;
  readonly triggerElRef: { current: HTMLButtonElement | null };
  readonly registerItem: (item: RegisteredMenuItem) => () => void;
  readonly getItems: () => RegisteredMenuItem[];
}

const MenuInternalContext = createContext<MenuInternalContextValue | null>(null);

/** @experimental */
export interface MenuProps {
  readonly open?: boolean | undefined;
  readonly defaultOpen?: boolean | undefined;
  readonly onOpenChange?: ((open: boolean) => void) | undefined;
  readonly children?: ReactNode | undefined;
}

/** @experimental */
export function Menu(props: MenuProps): ReactElement {
  const [uncontrolledOpen, setUncontrolledOpen] = useState(Boolean(props.defaultOpen));
  const isControlled = props.open !== undefined;
  const open = isControlled ? Boolean(props.open) : uncontrolledOpen;

  const triggerId = useId();
  const contentId = useId();
  const triggerElRef = useRef<HTMLButtonElement | null>(null);
  const itemsRef = useRef<Map<string, RegisteredMenuItem>>(new Map());

  const setOpen = useCallback(
    (next: boolean, restoreTriggerFocus = false) => {
      if (!isControlled) setUncontrolledOpen(next);
      props.onOpenChange?.(next);
      if (!next && restoreTriggerFocus) {
        queueMicrotask(() => {
          triggerElRef.current?.focus();
        });
      }
    },
    [isControlled, props.onOpenChange],
  );

  const registerItem = useCallback((item: RegisteredMenuItem) => {
    itemsRef.current.set(item.id, item);
    return () => {
      itemsRef.current.delete(item.id);
    };
  }, []);

  const getItems = useCallback((): RegisteredMenuItem[] => {
    return Array.from(itemsRef.current.values());
  }, []);

  const ctx = useMemo<MenuInternalContextValue>(
    () => ({ open, setOpen, triggerId, contentId, triggerElRef, registerItem, getItems }),
    [open, setOpen, triggerId, contentId, registerItem, getItems],
  );

  return createElement(MenuInternalContext.Provider, { value: ctx }, props.children);
}

/** @experimental */
export interface MenuTriggerProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const MenuTrigger = forwardRef<HTMLButtonElement, MenuTriggerProps>(
  function MenuTriggerInner(
    props: MenuTriggerProps,
    forwardedRef: ForwardedRef<HTMLButtonElement>,
  ): ReactElement {
    const ctx = useContext(MenuInternalContext);
    if (!ctx) throw new Error('<MenuTrigger /> must be used inside <Menu>');
    const { asChild, children, onClick, onKeyDown, onMouseDown, disabled, ...rest } = props;

    const handleMouseDown = composeEventHandlers(onMouseDown, (ev: MouseEvent<HTMLButtonElement>) => {
      // Preserve editor selection (`§8.3.2`) unless trigger is draggable (preventDefault cancels HTML5 drag)
      if (!(rest as { draggable?: boolean }).draggable) {
        ev.preventDefault();
      }
    });

    const handleClick = composeEventHandlers(onClick, () => {
      if (disabled) return;
      ctx.setOpen(!ctx.open, false);
    });

    const handleKeyDown = composeEventHandlers(onKeyDown, (ev: KeyboardEvent<HTMLButtonElement>) => {
      if (disabled) return;
      if (ev.key === 'ArrowDown' || ev.key === 'Enter' || ev.key === ' ') {
        ev.preventDefault();
        ctx.setOpen(true, false);
      }
    });

    return renderPolymorphicSlot(
      asChild,
      'button',
      {
        ...rest,
        id: rest.id ?? ctx.triggerId,
        ref: composeRefs(ctx.triggerElRef, forwardedRef),
        type: rest.type ?? 'button',
        'aria-haspopup': 'menu',
        'aria-expanded': ctx.open ? 'true' : 'false',
        ...(ctx.open ? { 'aria-controls': ctx.contentId } : {}),
        'data-state': ctx.open ? 'open' : 'closed',
        ...(disabled ? { 'aria-disabled': 'true', 'data-disabled': '' } : {}),
        onMouseDown: handleMouseDown,
        onClick: handleClick,
        onKeyDown: handleKeyDown,
      },
      children,
      createElement,
    );
  },
);
MenuTrigger.displayName = 'MenuTrigger';

/** @experimental */
export interface MenuContentProps extends HTMLAttributes<HTMLDivElement> {
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
  readonly placement?: FloatingPlacementOption | undefined;
  readonly offsetPx?: number | undefined;
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const MenuContent = forwardRef<HTMLDivElement, MenuContentProps>(
  function MenuContentInner(
    props: MenuContentProps,
    forwardedRef: ForwardedRef<HTMLDivElement>,
  ): ReactElement | null {
    const ctx = useContext(MenuInternalContext);
    if (!ctx) throw new Error('<MenuContent /> must be used inside <Menu>');

    const {
      portalContainer,
      placement = 'bottom-start',
      offsetPx = 6,
      asChild,
      children,
      onKeyDown,
      ...rest
    } = props;

    const menuElRef = useRef<HTMLDivElement | null>(null);
    const activeIdxRef = useRef<number>(-1);
    const typeaheadRef = useRef<{ buf: string; timer: ReturnType<typeof setTimeout> | null }>({
      buf: '',
      timer: null,
    });

    useEffect(() => {
      if (!ctx.open) return;
      const menuEl = menuElRef.current;
      const triggerEl = ctx.triggerElRef.current;
      const doc = (menuEl ?? triggerEl)?.ownerDocument;
      if (!doc) return;

      // Apply functional CSSOM positioning relative to trigger (set fixed BEFORE measuring so width is shrink-wrapped)
      if (menuEl && triggerEl) {
        menuEl.style.position = 'fixed';
        menuEl.style.width = 'max-content';
        const tRect = triggerEl.getBoundingClientRect();
        const mRect = menuEl.getBoundingClientRect();
        const view = doc.defaultView;
        const rtl = view ? view.getComputedStyle(triggerEl).direction === 'rtl' : false;
        const coords = defaultFloatingPositionAdapter.computePosition({
          anchor: tRect,
          floatingWidth: Math.min(mRect.width || 240, (view?.innerWidth ?? 1024) - 16),
          floatingHeight: mRect.height || 120,
          viewport: {
            width: view?.innerWidth ?? 1024,
            height: view?.innerHeight ?? 768,
            offsetLeft: 0,
            offsetTop: 0,
          },
          preferredPlacement: placement,
          offsetPx,
          paddingPx: 8,
          rtl,
        });
        menuEl.style.left = `${coords.x}px`;
        menuEl.style.top = `${coords.y}px`;
      }

      // Focus first enabled item
      const items = ctx.getItems();
      const firstIdx = items.findIndex((i) => !i.isDisabled());
      if (firstIdx >= 0) {
        activeIdxRef.current = firstIdx;
        items[firstIdx]?.getElement()?.focus();
      } else {
        menuEl?.focus();
      }

      const onDocPointerDown = (ev: Event): void => {
        const t = ev.target as Node | null;
        if (!t) return;
        if (menuEl?.contains(t) || triggerEl?.contains(t)) return;
        ctx.setOpen(false, false);
      };

      doc.addEventListener('pointerdown', onDocPointerDown, true);
      const releaseEscape = registerEscapeLayer(doc, () => {
        ctx.setOpen(false, true);
      });
      return () => {
        releaseEscape();
        doc.removeEventListener('pointerdown', onDocPointerDown, true);
        if (typeaheadRef.current.timer) {
          clearTimeout(typeaheadRef.current.timer);
          typeaheadRef.current.timer = null;
        }
      };
    }, [ctx.open, placement, offsetPx]);

    if (!ctx.open) return null;

    const handleKeyDown = composeEventHandlers(onKeyDown, (ev: KeyboardEvent<HTMLDivElement>) => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        ctx.setOpen(false, true);
        return;
      }
      if (ev.key === 'Tab') {
        ctx.setOpen(false, false);
        return;
      }
      const items = ctx.getItems();
      const descriptors = items.map((i) => ({
        disabled: i.isDisabled(),
        label: i.getLabel(),
      }));
      const res = defaultMenuKeyboardAdapter.resolveNextIndex({
        items: descriptors,
        currentIndex: activeIdxRef.current,
        key: ev.key,
        typeaheadBuffer: typeaheadRef.current.buf,
      });
      if (res.handled) {
        ev.preventDefault();
        activeIdxRef.current = res.nextIndex;
        typeaheadRef.current.buf = res.nextBuffer;
        if (typeaheadRef.current.timer) clearTimeout(typeaheadRef.current.timer);
        if (res.nextBuffer.length > 0) {
          typeaheadRef.current.timer = setTimeout(() => {
            typeaheadRef.current.buf = '';
          }, 500);
        }
        items[res.nextIndex]?.getElement()?.focus();
      }
    });

    const node = renderPolymorphicSlot(
      asChild,
      'div',
      {
        ...rest,
        id: rest.id ?? ctx.contentId,
        ref: composeRefs(menuElRef, forwardedRef),
        role: 'menu',
        tabIndex: -1,
        'aria-labelledby': rest['aria-labelledby'] ?? ctx.triggerId,
        'data-state': 'open',
        onKeyDown: handleKeyDown,
      },
      children,
      createElement,
    );

    const mountTarget = resolvePortalMountTarget(ctx.triggerElRef.current, portalContainer);
    return mountTarget ? createPortal(node, mountTarget) : node;
  },
);
MenuContent.displayName = 'MenuContent';

/** @experimental */
export interface MenuItemProps extends HTMLAttributes<HTMLDivElement> {
  readonly disabled?: boolean | undefined;
  readonly textValue?: string | undefined;
  readonly onSelect?: (() => void) | undefined;
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const MenuItem = forwardRef<HTMLDivElement, MenuItemProps>(function MenuItemInner(
  props: MenuItemProps,
  forwardedRef: ForwardedRef<HTMLDivElement>,
): ReactElement {
  const ctx = useContext(MenuInternalContext);
  if (!ctx) throw new Error('<MenuItem /> must be used inside <Menu>');
  const { disabled = false, textValue, onSelect, asChild, children, onClick, onKeyDown, ...rest } = props;

  const itemId = useId();
  const elRef = useRef<HTMLDivElement | null>(null);
  const disabledRef = useRef(disabled);
  disabledRef.current = disabled;
  const textValueRef = useRef(textValue);
  textValueRef.current = textValue;

  useEffect(() => {
    return ctx.registerItem({
      id: itemId,
      getElement: () => elRef.current,
      isDisabled: () => disabledRef.current,
      getLabel: () => textValueRef.current ?? elRef.current?.textContent ?? '',
    });
  }, [ctx, itemId]);

  const activate = (): void => {
    if (disabled) return;
    onSelect?.();
    ctx.setOpen(false, true);
  };

  const handleClick = composeEventHandlers(onClick, (ev: MouseEvent<HTMLDivElement>) => {
    if (disabled) {
      ev.preventDefault();
      return;
    }
    activate();
  });

  const handleKeyDown = composeEventHandlers(onKeyDown, (ev: KeyboardEvent<HTMLDivElement>) => {
    if (ev.key === 'Enter' || ev.key === ' ') {
      ev.preventDefault();
      activate();
    }
  });

  return renderPolymorphicSlot(
    asChild,
    'div',
    {
      ...rest,
      ref: composeRefs(elRef, forwardedRef),
      role: 'menuitem',
      tabIndex: -1,
      ...(disabled ? { 'aria-disabled': 'true', 'data-disabled': '' } : {}),
      onClick: handleClick,
      onKeyDown: handleKeyDown,
    },
    children,
    createElement,
  );
});
MenuItem.displayName = 'MenuItem';

/** @experimental */
export interface MenuSeparatorProps extends HTMLAttributes<HTMLDivElement> {
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const MenuSeparator = forwardRef<HTMLDivElement, MenuSeparatorProps>(
  function MenuSeparatorInner(
    props: MenuSeparatorProps,
    forwardedRef: ForwardedRef<HTMLDivElement>,
  ): ReactElement {
    const { asChild, children, ...rest } = props;
    return renderPolymorphicSlot(
      asChild,
      'div',
      { ...rest, ref: forwardedRef, role: 'separator' },
      children,
      createElement,
    );
  },
);
MenuSeparator.displayName = 'MenuSeparator';
