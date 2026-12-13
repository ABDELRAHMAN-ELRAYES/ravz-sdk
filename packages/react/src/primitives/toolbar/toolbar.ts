"use client";

/**
 * In-House WAI-ARIA Toolbar & Roving-Tabindex Primitives (`@ravz/react/src/primitives/toolbar/toolbar.ts`, §10.2, ADR-W11).
 *
 * Primitives: `Toolbar`, `ToolbarGroup`, `ToolbarButton`, `ToolbarToggle`, `ToolbarDropdown`,
 * `ToolbarSeparator`, `ToolbarCustomItem`.
 *
 * Guarantees:
 * - Required accessible name (`aria-label` or `aria-labelledby`, emitting `RCT-006` when absent).
 * - Single tab stop roving `tabIndex` (`0` on active stop, `-1` on all other stops).
 * - `ArrowLeft` / `ArrowRight` / `ArrowUp` / `ArrowDown` (mirrored automatically under `dir="rtl"`), `Home`, `End`.
 * - Dynamic item mount/unmount healing: if the active stop unmounts or hides, roving focus heals to the nearest surviving item.
 * - Disabled items remain focusable via `aria-disabled="true"` by default (`focusableWhenDisabled = true`) so screen-reader
 *   and keyboard users can discover unavailable commands (`ADR-W11`).
 * - Preserves editor selection on pointer down and returns focus to the surface on `Escape` or command activation.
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
import { RavzInternalContext } from '../../provider/provider';
import { isDevelopmentMode, useIsomorphicLayoutEffect } from '../../ssr';
import {
  composeEventHandlers,
  composeRefs,
  renderPolymorphicSlot,
  useFocusVisibleState,
} from '../internal/slot';
import { Menu, MenuContent, MenuTrigger, type MenuContentProps } from '../menu/menu';

interface RegisteredToolbarStop {
  readonly id: string;
  readonly getElement: () => HTMLElement | null;
  readonly isDisabled: () => boolean;
  readonly focusableWhenDisabled: boolean;
}

interface ToolbarRovingContextValue {
  readonly orientation: 'horizontal' | 'vertical';
  readonly activeStopId: string | null;
  readonly registerStop: (stop: RegisteredToolbarStop) => () => void;
  readonly setActiveStopId: (id: string) => void;
  readonly moveFocusByKey: (fromId: string, key: string, toolbarEl: HTMLElement | null) => boolean;
  readonly returnFocusToEditor: () => void;
}

const ToolbarRovingContext = createContext<ToolbarRovingContextValue | null>(null);

/** @public */
export interface ToolbarProps extends HTMLAttributes<HTMLDivElement> {
  readonly orientation?: 'horizontal' | 'vertical' | undefined;
  readonly asChild?: boolean | undefined;
  /** Registers this toolbar as the target of the surface's `Alt+F10` shortcut (`default: true`). */
  readonly primaryEditorToolbar?: boolean | undefined;
}

function isEffectiveRtl(el: HTMLElement | null): boolean {
  if (!el) return false;
  let cur: HTMLElement | null = el;
  while (cur) {
    const dir = cur.getAttribute('dir');
    if (dir === 'rtl') return true;
    if (dir === 'ltr') return false;
    cur = cur.parentElement;
  }
  const view = el.ownerDocument?.defaultView;
  return view ? view.getComputedStyle(el).direction === 'rtl' : false;
}

function sortStopsByDomOrder(stops: readonly RegisteredToolbarStop[]): RegisteredToolbarStop[] {
  return stops.slice().sort((a, b) => {
    const elA = a.getElement();
    const elB = b.getElement();
    if (!elA || !elB || elA === elB) return 0;
    const pos = elA.compareDocumentPosition(elB);
    if (pos & 4) return -1; // elB follows elA
    if (pos & 2) return 1;
    return 0;
  });
}

/** @public */
export const Toolbar = forwardRef<HTMLDivElement, ToolbarProps>(function ToolbarInner(
  props: ToolbarProps,
  forwardedRef: ForwardedRef<HTMLDivElement>,
): ReactElement {
  const {
    orientation = 'horizontal',
    asChild,
    primaryEditorToolbar = true,
    children,
    onKeyDown,
    ...restProps
  } = props;

  const providerCtx = useContext(RavzInternalContext);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const stopsRef = useRef<Map<string, RegisteredToolbarStop>>(new Map());
  const [activeStopId, setActiveStopIdState] = useState<string | null>(null);
  const warnedMissingNameRef = useRef(false);

  // Accessible name diagnostic (`RCT-006`)
  useEffect(() => {
    if (!isDevelopmentMode() || warnedMissingNameRef.current) return;
    const hasLabel =
      (typeof restProps['aria-label'] === 'string' && restProps['aria-label'].trim().length > 0) ||
      (typeof restProps['aria-labelledby'] === 'string' && restProps['aria-labelledby'].trim().length > 0);
    if (!hasLabel) {
      warnedMissingNameRef.current = true;
      providerCtx?.emitReactDiagnostic(
        'RCT-006',
        'RCT-006: <Toolbar /> requires an accessible name via `aria-label` or `aria-labelledby`',
        'warning',
      );
    }
  }, [restProps['aria-label'], restProps['aria-labelledby'], providerCtx]);

  const getEligibleStops = useCallback((): RegisteredToolbarStop[] => {
    const all = Array.from(stopsRef.current.values()).filter((s) => {
      const el = s.getElement();
      if (!el || el.hasAttribute('hidden')) return false;
      if (s.isDisabled() && !s.focusableWhenDisabled) return false;
      return true;
    });
    return sortStopsByDomOrder(all);
  }, []);

  const registerStop = useCallback(
    (stop: RegisteredToolbarStop): (() => void) => {
      stopsRef.current.set(stop.id, stop);
      setActiveStopIdState((prev) => prev ?? stop.id);
      return () => {
        stopsRef.current.delete(stop.id);
        setActiveStopIdState((prev) => {
          if (prev !== stop.id) return prev;
          const remaining = getEligibleStops();
          return remaining[0]?.id ?? null;
        });
      };
    },
    [getEligibleStops],
  );

  // Register `Alt+F10` toolbar focus callback on `RavzProvider` (`§10.2.7`)
  useEffect(() => {
    if (!primaryEditorToolbar || !providerCtx) return;
    const focusToolbar = (): boolean => {
      const stops = getEligibleStops();
      if (stops.length === 0) return false;
      const target = stops.find((s) => s.id === activeStopId) ?? stops[0]!;
      const el = target.getElement();
      if (!el) return false;
      setActiveStopIdState(target.id);
      el.focus();
      return true;
    };
    providerCtx.setToolbarFocusCallback(focusToolbar);
    return () => {
      providerCtx.setToolbarFocusCallback(null);
    };
  }, [primaryEditorToolbar, providerCtx, getEligibleStops, activeStopId]);

  const moveFocusByKey = useCallback(
    (fromId: string, key: string, toolbarEl: HTMLElement | null): boolean => {
      const stops = getEligibleStops();
      if (stops.length === 0) return false;
      const rtl = isEffectiveRtl(toolbarEl);
      const isHoriz = orientation === 'horizontal';

      let delta = 0;
      if (isHoriz) {
        if (key === 'ArrowRight') delta = rtl ? -1 : 1;
        else if (key === 'ArrowLeft') delta = rtl ? 1 : -1;
      } else {
        if (key === 'ArrowDown') delta = 1;
        else if (key === 'ArrowUp') delta = -1;
      }

      if (key === 'Home') {
        const first = stops[0]!;
        setActiveStopIdState(first.id);
        first.getElement()?.focus();
        return true;
      }
      if (key === 'End') {
        const last = stops[stops.length - 1]!;
        setActiveStopIdState(last.id);
        last.getElement()?.focus();
        return true;
      }
      if (delta !== 0) {
        const idx = stops.findIndex((s) => s.id === fromId);
        const nextIdx = idx === -1 ? 0 : (idx + delta + stops.length) % stops.length;
        const target = stops[nextIdx]!;
        setActiveStopIdState(target.id);
        target.getElement()?.focus();
        return true;
      }
      return false;
    },
    [getEligibleStops, orientation],
  );

  const returnFocusToEditor = useCallback((): void => {
    providerCtx?.getActiveSurface()?.focus({ preventScroll: true });
  }, [providerCtx]);

  const ctxVal = useMemo<ToolbarRovingContextValue>(
    () => ({
      orientation,
      activeStopId,
      registerStop,
      setActiveStopId: setActiveStopIdState,
      moveFocusByKey,
      returnFocusToEditor,
    }),
    [orientation, activeStopId, registerStop, moveFocusByKey, returnFocusToEditor],
  );

  const handleKeyDown = composeEventHandlers(onKeyDown, (ev: KeyboardEvent<HTMLDivElement>) => {
    if (ev.key === 'Escape') {
      ev.preventDefault();
      returnFocusToEditor();
    }
  });

  const slotProps: Record<string, unknown> = {
    ...restProps,
    ref: composeRefs(rootRef, forwardedRef),
    role: 'toolbar',
    'aria-orientation': orientation,
    'data-orientation': orientation,
    onKeyDown: handleKeyDown,
  };

  return createElement(
    ToolbarRovingContext.Provider,
    { value: ctxVal },
    renderPolymorphicSlot(asChild, 'div', slotProps, children, createElement),
  );
});
Toolbar.displayName = 'Toolbar';

/** @public */
export interface ToolbarGroupProps extends HTMLAttributes<HTMLDivElement> {
  readonly asChild?: boolean | undefined;
}

/** @public */
export const ToolbarGroup = forwardRef<HTMLDivElement, ToolbarGroupProps>(function ToolbarGroupInner(
  props: ToolbarGroupProps,
  forwardedRef: ForwardedRef<HTMLDivElement>,
): ReactElement {
  const { asChild, children, ...rest } = props;
  return renderPolymorphicSlot(
    asChild,
    'div',
    { ...rest, ref: forwardedRef, role: 'group' },
    children,
    createElement,
  );
});
ToolbarGroup.displayName = 'ToolbarGroup';

/** @public */
export interface ToolbarSeparatorProps extends HTMLAttributes<HTMLDivElement> {
  readonly orientation?: 'horizontal' | 'vertical' | undefined;
  readonly asChild?: boolean | undefined;
}

/** @public */
export const ToolbarSeparator = forwardRef<HTMLDivElement, ToolbarSeparatorProps>(
  function ToolbarSeparatorInner(
    props: ToolbarSeparatorProps,
    forwardedRef: ForwardedRef<HTMLDivElement>,
  ): ReactElement {
    const toolbarCtx = useContext(ToolbarRovingContext);
    const sepOrientation =
      props.orientation ?? (toolbarCtx?.orientation === 'vertical' ? 'horizontal' : 'vertical');
    const { asChild, children, orientation: _o, ...rest } = props;
    return renderPolymorphicSlot(
      asChild,
      'div',
      {
        ...rest,
        ref: forwardedRef,
        role: 'separator',
        'aria-orientation': sepOrientation,
        'data-orientation': sepOrientation,
      },
      children,
      createElement,
    );
  },
);
ToolbarSeparator.displayName = 'ToolbarSeparator';

function useToolbarRovingItem(options: {
  readonly disabled: boolean;
  readonly focusableWhenDisabled: boolean;
}) {
  const toolbarCtx = useContext(ToolbarRovingContext);
  const stopId = useId();
  const elRef = useRef<HTMLElement | null>(null);
  const disabledRef = useRef(options.disabled);
  disabledRef.current = options.disabled;

  useIsomorphicLayoutEffect(() => {
    if (!toolbarCtx) return;
    return toolbarCtx.registerStop({
      id: stopId,
      getElement: () => elRef.current,
      isDisabled: () => disabledRef.current,
      focusableWhenDisabled: options.focusableWhenDisabled,
    });
  }, [toolbarCtx, stopId, options.focusableWhenDisabled]);

  const isCurrentStop = toolbarCtx ? toolbarCtx.activeStopId === stopId : true;
  const tabIndex = !toolbarCtx
    ? options.disabled && !options.focusableWhenDisabled
      ? -1
      : 0
    : isCurrentStop
      ? 0
      : -1;

  return { toolbarCtx, stopId, elRef, tabIndex };
}

/** @public */
export interface ToolbarButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'disabled'> {
  readonly disabled?: boolean | undefined;
  readonly active?: boolean | undefined;
  /** Keeps disabled toolbar buttons focusable via `aria-disabled="true"` (`default: true`, ADR-W11). */
  readonly focusableWhenDisabled?: boolean | undefined;
  readonly returnFocusToEditor?: boolean | undefined;
  readonly asChild?: boolean | undefined;
}

/** @public */
export const ToolbarButton = forwardRef<HTMLButtonElement, ToolbarButtonProps>(
  function ToolbarButtonInner(
    props: ToolbarButtonProps,
    forwardedRef: ForwardedRef<HTMLButtonElement>,
  ): ReactElement {
    const {
      disabled = false,
      active = false,
      focusableWhenDisabled = true,
      returnFocusToEditor = true,
      asChild,
      children,
      onClick,
      onKeyDown,
      onFocus,
      onBlur,
      onMouseDown,
      ...rest
    } = props;

    const { toolbarCtx, stopId, elRef, tabIndex } = useToolbarRovingItem({
      disabled,
      focusableWhenDisabled,
    });
    const fv = useFocusVisibleState();

    const handleMouseDown = composeEventHandlers(onMouseDown, (ev: MouseEvent<HTMLButtonElement>) => {
      // Preserve editor DOM selection when activating toolbar button via pointer (`§8.3.2`)
      ev.preventDefault();
    });

    const handleClick = (ev: MouseEvent<HTMLButtonElement>): void => {
      if (disabled) {
        ev.preventDefault();
        return;
      }
      onClick?.(ev);
      if (!ev.defaultPrevented && returnFocusToEditor) {
        toolbarCtx?.returnFocusToEditor();
      }
    };

    const handleKeyDown = composeEventHandlers(onKeyDown, (ev: KeyboardEvent<HTMLButtonElement>) => {
      if (disabled && (ev.key === 'Enter' || ev.key === ' ')) {
        ev.preventDefault();
        return;
      }
      if (toolbarCtx) {
        const toolbarRoot = elRef.current?.closest('[role="toolbar"]') as HTMLElement | null;
        if (toolbarCtx.moveFocusByKey(stopId, ev.key, toolbarRoot)) {
          ev.preventDefault();
        }
      }
    });

    const handleFocus = composeEventHandlers(onFocus, (ev) => {
      toolbarCtx?.setActiveStopId(stopId);
      fv.onFocusTrack(ev);
    });

    const handleBlur = composeEventHandlers(onBlur, () => {
      fv.onBlurTrack();
    });

    const slotProps: Record<string, unknown> = {
      ...rest,
      ref: composeRefs(elRef as ForwardedRef<HTMLButtonElement>, forwardedRef),
      type: rest.type ?? 'button',
      tabIndex,
      ...(disabled && !focusableWhenDisabled ? { disabled: true } : {}),
      ...(disabled ? { 'aria-disabled': 'true', 'data-disabled': '' } : {}),
      ...(active ? { 'data-active': '' } : {}),
      'data-state': active ? 'on' : 'off',
      ...(fv.isFocusVisible ? { 'data-focus-visible': '' } : {}),
      onMouseDown: handleMouseDown,
      onClick: handleClick,
      onKeyDown: handleKeyDown,
      onFocus: handleFocus,
      onBlur: handleBlur,
    };

    return renderPolymorphicSlot(asChild, 'button', slotProps, children, createElement);
  },
);
ToolbarButton.displayName = 'ToolbarButton';

/** @public */
export interface ToolbarToggleProps extends Omit<ToolbarButtonProps, 'active'> {
  readonly pressed: boolean;
  readonly onPressedChange?: ((pressed: boolean) => void) | undefined;
}

/** @public */
export const ToolbarToggle = forwardRef<HTMLButtonElement, ToolbarToggleProps>(
  function ToolbarToggleInner(
    props: ToolbarToggleProps,
    forwardedRef: ForwardedRef<HTMLButtonElement>,
  ): ReactElement {
    const { pressed, onPressedChange, onClick, ...rest } = props;
    return createElement(ToolbarButton, {
      ...rest,
      ref: forwardedRef,
      active: pressed,
      'aria-pressed': pressed ? 'true' : 'false',
      onClick: (ev: MouseEvent<HTMLButtonElement>) => {
        onClick?.(ev);
        if (!ev.defaultPrevented && !rest.disabled) {
          onPressedChange?.(!pressed);
        }
      },
    });
  },
);
ToolbarToggle.displayName = 'ToolbarToggle';

/** @experimental */
export interface ToolbarCustomItemProps extends HTMLAttributes<HTMLDivElement> {
  readonly disabled?: boolean | undefined;
  readonly focusableWhenDisabled?: boolean | undefined;
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const ToolbarCustomItem = forwardRef<HTMLDivElement, ToolbarCustomItemProps>(
  function ToolbarCustomItemInner(
    props: ToolbarCustomItemProps,
    forwardedRef: ForwardedRef<HTMLDivElement>,
  ): ReactElement {
    const {
      disabled = false,
      focusableWhenDisabled = true,
      asChild,
      children,
      onKeyDown,
      onFocus,
      ...rest
    } = props;

    const { toolbarCtx, stopId, elRef, tabIndex } = useToolbarRovingItem({
      disabled,
      focusableWhenDisabled,
    });

    const handleKeyDown = composeEventHandlers(onKeyDown, (ev: KeyboardEvent<HTMLDivElement>) => {
      if (toolbarCtx) {
        const toolbarRoot = elRef.current?.closest('[role="toolbar"]') as HTMLElement | null;
        if (toolbarCtx.moveFocusByKey(stopId, ev.key, toolbarRoot)) {
          ev.preventDefault();
        }
      }
    });

    const handleFocus = composeEventHandlers(onFocus, () => {
      toolbarCtx?.setActiveStopId(stopId);
    });

    return renderPolymorphicSlot(
      asChild,
      'div',
      {
        ...rest,
        ref: composeRefs(elRef as ForwardedRef<HTMLDivElement>, forwardedRef),
        tabIndex,
        ...(disabled ? { 'aria-disabled': 'true', 'data-disabled': '' } : {}),
        onKeyDown: handleKeyDown,
        onFocus: handleFocus,
      },
      children,
      createElement,
    );
  },
);
ToolbarCustomItem.displayName = 'ToolbarCustomItem';

/** @public */
export interface ToolbarDropdownProps {
  readonly triggerLabel: string;
  readonly triggerChildren: ReactNode;
  readonly children: ReactNode;
  readonly disabled?: boolean | undefined;
  readonly contentProps?: Omit<MenuContentProps, 'children'> | undefined;
}

/**
 * Menu-button dropdown integrated into the toolbar's single-tab-stop roving order (`§10.2.5`).
 * @public
 */
export function ToolbarDropdown(props: ToolbarDropdownProps): ReactElement {
  const { disabled = false, triggerLabel, triggerChildren, children, contentProps } = props;
  const { toolbarCtx, stopId, elRef, tabIndex } = useToolbarRovingItem({
    disabled,
    focusableWhenDisabled: true,
  });

  return createElement(
    Menu,
    null,
    createElement(
      MenuTrigger,
      {
        ref: elRef as ForwardedRef<HTMLButtonElement>,
        tabIndex,
        disabled,
        'aria-label': triggerLabel,
        onFocus: () => toolbarCtx?.setActiveStopId(stopId),
        onKeyDown: (ev: KeyboardEvent<HTMLButtonElement>) => {
          if (ev.key === 'ArrowLeft' || ev.key === 'ArrowRight' || ev.key === 'Home' || ev.key === 'End') {
            if (toolbarCtx) {
              const toolbarRoot = elRef.current?.closest('[role="toolbar"]') as HTMLElement | null;
              if (toolbarCtx.moveFocusByKey(stopId, ev.key, toolbarRoot)) {
                ev.preventDefault();
              }
            }
          }
        },
      },
      triggerChildren,
    ),
    createElement(MenuContent, contentProps ?? {}, children),
  );
}
