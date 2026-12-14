"use client";

/**
 * Headless Modal Dialog Primitives over Swappable Internal Focus-Trap Adapter
 * (`@ravz/react/src/primitives/dialog/dialog.ts`, §10.3, ADR-W05).
 *
 * Preserves editor selection when opened, sets background siblings `inert` / `aria-hidden`,
 * traps `Tab` / `Shift+Tab`, dismisses on `Escape`, and restores focus on close.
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
import { RavzInternalContext } from '../../provider/provider';
import { registerEscapeLayer } from '../internal/escape-stack';
import { defaultDialogFocusTrapAdapter } from '../internal/overlay-adapters';
import {
  composeEventHandlers,
  composeRefs,
  renderPolymorphicSlot,
  resolvePortalMountTarget,
} from '../internal/slot';

interface DialogInternalContextValue {
  readonly open: boolean;
  readonly setOpen: (next: boolean) => void;
  readonly titleId: string;
  readonly descriptionId: string;
  readonly hasDescription: boolean;
  readonly setHasDescription: (v: boolean) => void;
  readonly triggerElRef: { current: HTMLElement | null };
}

const DialogInternalContext = createContext<DialogInternalContextValue | null>(null);

/** @experimental */
export interface DialogProps {
  readonly open?: boolean | undefined;
  readonly defaultOpen?: boolean | undefined;
  readonly onOpenChange?: ((open: boolean) => void) | undefined;
  readonly returnFocusToEditorOnClose?: boolean | undefined;
  readonly children?: ReactNode | undefined;
}

/** @experimental */
export function Dialog(props: DialogProps): ReactElement {
  const [uncontrolledOpen, setUncontrolledOpen] = useState(Boolean(props.defaultOpen));
  const [hasDescription, setHasDescription] = useState(false);
  const isControlled = props.open !== undefined;
  const open = isControlled ? Boolean(props.open) : uncontrolledOpen;

  const providerCtx = useContext(RavzInternalContext);
  const titleId = useId();
  const descriptionId = useId();
  const triggerElRef = useRef<HTMLElement | null>(null);
  const previousActiveRef = useRef<HTMLElement | null>(null);

  const setOpen = useCallback(
    (next: boolean) => {
      if (next && typeof document !== 'undefined') {
        previousActiveRef.current = (triggerElRef.current?.ownerDocument ?? document).activeElement as HTMLElement | null;
      }
      if (!isControlled) setUncontrolledOpen(next);
      props.onOpenChange?.(next);
      if (!next) {
        queueMicrotask(() => {
          if (props.returnFocusToEditorOnClose) {
            providerCtx?.getActiveSurface()?.focus({ preventScroll: true });
          } else if (triggerElRef.current) {
            triggerElRef.current.focus();
          } else {
            previousActiveRef.current?.focus?.();
          }
        });
      }
    },
    [isControlled, props.onOpenChange, props.returnFocusToEditorOnClose, providerCtx],
  );

  const ctx = useMemo<DialogInternalContextValue>(
    () => ({
      open,
      setOpen,
      titleId,
      descriptionId,
      hasDescription,
      setHasDescription,
      triggerElRef,
    }),
    [open, setOpen, titleId, descriptionId, hasDescription],
  );

  return createElement(DialogInternalContext.Provider, { value: ctx }, props.children);
}

/** @experimental */
export interface DialogTriggerProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const DialogTrigger = forwardRef<HTMLButtonElement, DialogTriggerProps>(
  function DialogTriggerInner(
    props: DialogTriggerProps,
    forwardedRef: ForwardedRef<HTMLButtonElement>,
  ): ReactElement {
    const ctx = useContext(DialogInternalContext);
    if (!ctx) throw new Error('<DialogTrigger /> must be used inside <Dialog>');
    const { asChild, children, onClick, onMouseDown, ...rest } = props;

    return renderPolymorphicSlot(
      asChild,
      'button',
      {
        ...rest,
        ref: composeRefs(ctx.triggerElRef as ForwardedRef<HTMLButtonElement>, forwardedRef),
        type: rest.type ?? 'button',
        'aria-haspopup': 'dialog',
        'aria-expanded': ctx.open ? 'true' : 'false',
        'data-state': ctx.open ? 'open' : 'closed',
        onMouseDown: composeEventHandlers(onMouseDown, (ev: MouseEvent<HTMLButtonElement>) => {
          ev.preventDefault();
        }),
        onClick: composeEventHandlers(onClick, () => {
          if (!rest.disabled) ctx.setOpen(true);
        }),
      },
      children,
      createElement,
    );
  },
);
DialogTrigger.displayName = 'DialogTrigger';

/** @experimental */
export interface DialogContentProps extends HTMLAttributes<HTMLDivElement> {
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
  readonly dismissOnOutsideClick?: boolean | undefined;
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const DialogContent = forwardRef<HTMLDivElement, DialogContentProps>(
  function DialogContentInner(
    props: DialogContentProps,
    forwardedRef: ForwardedRef<HTMLDivElement>,
  ): ReactElement | null {
    const ctx = useContext(DialogInternalContext);
    if (!ctx) throw new Error('<DialogContent /> must be used inside <Dialog>');

    const {
      portalContainer,
      dismissOnOutsideClick = true,
      asChild,
      children,
      onKeyDown,
      ...rest
    } = props;

    const dialogElRef = useRef<HTMLDivElement | null>(null);

    useEffect(() => {
      if (!ctx.open) return;
      const el = dialogElRef.current;
      if (!el) return;

      const releaseInert = defaultDialogFocusTrapAdapter.setSiblingsInert(el);

      const firstFocusable = el.querySelector<HTMLElement>(
        'input:not([disabled]), button:not([disabled]), [href], select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
      );
      (firstFocusable ?? el).focus();

      const doc = el.ownerDocument;
      const onDocPointerDown = (ev: Event): void => {
        if (!dismissOnOutsideClick) return;
        const t = ev.target as Node | null;
        if (t && !el.contains(t)) {
          ctx.setOpen(false);
        }
      };
      doc.addEventListener('pointerdown', onDocPointerDown, true);
      const releaseEscape = registerEscapeLayer(doc, () => {
        ctx.setOpen(false);
      });

      return () => {
        releaseEscape();
        doc.removeEventListener('pointerdown', onDocPointerDown, true);
        releaseInert();
      };
    }, [ctx.open, dismissOnOutsideClick]);

    if (!ctx.open) return null;

    const handleKeyDown = composeEventHandlers(onKeyDown, (ev: KeyboardEvent<HTMLDivElement>) => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        ctx.setOpen(false);
        return;
      }
      if (ev.key === 'Tab' && dialogElRef.current) {
        if (defaultDialogFocusTrapAdapter.trapTabKey(dialogElRef.current, ev.shiftKey)) {
          ev.preventDefault();
        }
      }
    });

    const node = renderPolymorphicSlot(
      asChild,
      'div',
      {
        ...rest,
        ref: composeRefs(dialogElRef, forwardedRef),
        role: 'dialog',
        'aria-modal': 'true',
        'aria-labelledby': rest['aria-labelledby'] ?? ctx.titleId,
        ...(ctx.hasDescription
          ? { 'aria-describedby': rest['aria-describedby'] ?? ctx.descriptionId }
          : {}),
        tabIndex: -1,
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
DialogContent.displayName = 'DialogContent';

/** @experimental */
export interface DialogTitleProps extends HTMLAttributes<HTMLHeadingElement> {
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const DialogTitle = forwardRef<HTMLHeadingElement, DialogTitleProps>(
  function DialogTitleInner(
    props: DialogTitleProps,
    forwardedRef: ForwardedRef<HTMLHeadingElement>,
  ): ReactElement {
    const ctx = useContext(DialogInternalContext);
    const { asChild, children, ...rest } = props;
    return renderPolymorphicSlot(
      asChild,
      'h2',
      { ...rest, id: rest.id ?? ctx?.titleId, ref: forwardedRef },
      children,
      createElement,
    );
  },
);
DialogTitle.displayName = 'DialogTitle';

/** @experimental */
export interface DialogDescriptionProps extends HTMLAttributes<HTMLParagraphElement> {
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const DialogDescription = forwardRef<HTMLParagraphElement, DialogDescriptionProps>(
  function DialogDescriptionInner(
    props: DialogDescriptionProps,
    forwardedRef: ForwardedRef<HTMLParagraphElement>,
  ): ReactElement {
    const ctx = useContext(DialogInternalContext);
    useEffect(() => {
      ctx?.setHasDescription(true);
      return () => ctx?.setHasDescription(false);
    }, [ctx]);
    const { asChild, children, ...rest } = props;
    return renderPolymorphicSlot(
      asChild,
      'p',
      { ...rest, id: rest.id ?? ctx?.descriptionId, ref: forwardedRef },
      children,
      createElement,
    );
  },
);
DialogDescription.displayName = 'DialogDescription';

/** @experimental */
export interface DialogCloseProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  readonly asChild?: boolean | undefined;
}

/** @experimental */
export const DialogClose = forwardRef<HTMLButtonElement, DialogCloseProps>(
  function DialogCloseInner(
    props: DialogCloseProps,
    forwardedRef: ForwardedRef<HTMLButtonElement>,
  ): ReactElement {
    const ctx = useContext(DialogInternalContext);
    const { asChild, children, onClick, ...rest } = props;
    return renderPolymorphicSlot(
      asChild,
      'button',
      {
        ...rest,
        ref: forwardedRef,
        type: rest.type ?? 'button',
        onClick: composeEventHandlers(onClick, () => ctx?.setOpen(false)),
      },
      children,
      createElement,
    );
  },
);
DialogClose.displayName = 'DialogClose';
