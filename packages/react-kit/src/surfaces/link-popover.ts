"use client";

/**
 * Link Editing Popover (`@ravz/react-kit/src/surfaces/link-popover.ts`, §10.5, §16.3, ADR-K07).
 *
 * - Destination validity is strictly engine-authoritative (`ApplyLink` refusal `TXT-UNSAFE-URL`
 *   renders as a localized inline error via `formatRefusalReason`).
 * - Focus moves into the URL input on open and returns to the editor on close or `Escape`.
 * - In read-only mode, shows only a safe `rel="noopener noreferrer"` link open action.
 */

import {
  createElement,
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type ReactElement,
} from 'react';
import {
  commands,
  FloatingLayer,
  useCapabilityDetails,
  useCommands,
  useSelection,
  useSurfaceGeometry,
  type VirtualAnchorRect,
} from '@ravz/react';
import { formatRefusalReason } from '../i18n/format';
import { KitIcon } from '../icons/icons';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';

/** @public */
export interface LinkPopoverProps {
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/** @public */
export function LinkPopover(props: LinkPopoverProps): ReactElement | null {
  const { open, onOpenChange, classNames, portalContainer } = props;
  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const selection = useSelection();
  const geometry = useSurfaceGeometry();
  const { dispatch } = useCommands();

  const [href, setHref] = useState(capabilities.activeLink?.href ?? '');
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const popoverRef = useRef<HTMLDivElement | null>(null);
  const inputId = useId();
  const errorId = useId();

  useEffect(() => {
    if (!open) return;
    setHref(capabilities.activeLink?.href ?? '');
    setErrorMsg(null);
    requestAnimationFrame(() => {
      inputRef.current?.focus();
    });
    const surf = geometry.getSurfaceElement();
    const doc = surf?.ownerDocument;
    if (!doc) return;
    const onDocKeyDown = (ev: globalThis.KeyboardEvent): void => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        onOpenChange(false);
        surf?.focus({ preventScroll: true });
      }
    };
    const onDocPointerDown = (ev: Event): void => {
      const t = ev.target as Node | null;
      if (t && popoverRef.current?.contains(t)) return;
      onOpenChange(false);
    };
    doc.addEventListener('keydown', onDocKeyDown, true);
    doc.addEventListener('pointerdown', onDocPointerDown, true);
    return () => {
      doc.removeEventListener('keydown', onDocKeyDown, true);
      doc.removeEventListener('pointerdown', onDocPointerDown, true);
    };
  }, [open, capabilities.activeLink?.href, geometry, onOpenChange]);

  const closeAndReturnFocus = (): void => {
    onOpenChange(false);
    geometry.getSurfaceElement()?.focus({ preventScroll: true });
  };

  if (!open) return null;

  const getAnchorRect = (): VirtualAnchorRect | null => {
    const rects = geometry.getSelectionRects(selection);
    return rects[0] ?? geometry.getCaretRect();
  };

  const handleSubmit = (ev: FormEvent): void => {
    ev.preventDefault();
    const outcome = dispatch(commands.applyLink(href.trim()));
    if (outcome.status === 'rejected') {
      setErrorMsg(formatRefusalReason(themeCtx.messages, outcome.error.code));
      return;
    }
    if (outcome.status === 'not_applicable') {
      setErrorMsg(themeCtx.messages['refusal.CMD-CANNOT-EXECUTE']);
      return;
    }
    setErrorMsg(null);
    closeAndReturnFocus();
  };

  const handleRemove = (): void => {
    dispatch(commands.removeLink());
    closeAndReturnFocus();
  };

  const handleKeyDown = (ev: KeyboardEvent<HTMLElement>): void => {
    if (ev.key === 'Escape') {
      ev.preventDefault();
      closeAndReturnFocus();
    }
  };

  const readOnly = capabilities.readOnly;
  const existingHref = capabilities.activeLink?.href;

  return createElement(
    FloatingLayer,
    {
      open: true,
      getAnchorRect,
      placement: 'bottom-start',
      offsetPx: 8,
      portalContainer: portalContainer ?? themeCtx.portalContainer,
    },
    createElement(
      'div',
      {
        ref: popoverRef,
        role: 'dialog',
        'aria-label': themeCtx.messages['link.title'],
        className: classNames?.['link-popover'],
        'data-ravz-part': 'link-popover',
        onKeyDown: handleKeyDown,
      },
      readOnly
        ? existingHref
          ? createElement(
              'a',
              {
                href: existingHref,
                target: '_blank',
                rel: 'noopener noreferrer',
              },
              createElement(KitIcon, { name: 'external-link', size: 14 }),
              ' ',
              themeCtx.messages['link.open'],
            )
          : null
        : createElement(
            'form',
            { onSubmit: handleSubmit },
            createElement('label', { htmlFor: inputId }, themeCtx.messages['link.urlLabel']),
            createElement('input', {
              ref: inputRef,
              id: inputId,
              type: 'url',
              value: href,
              placeholder: themeCtx.messages['link.urlPlaceholder'],
              'aria-invalid': errorMsg ? true : undefined,
              'aria-describedby': errorMsg ? errorId : undefined,
              onChange: (ev: { target: { value: string } }) => {
                setHref(ev.target.value);
                if (errorMsg) setErrorMsg(null);
              },
            }),
            errorMsg
              ? createElement(
                  'div',
                  { id: errorId, role: 'alert', 'data-ravz-part': 'error' },
                  errorMsg,
                )
              : null,
            createElement(
              'div',
              { 'data-ravz-part': 'toolbar-group' },
              createElement(
                'button',
                { type: 'submit', 'data-ravz-button-variant': 'primary' },
                themeCtx.messages['link.apply'],
              ),
              existingHref
                ? createElement(
                    'button',
                    {
                      type: 'button',
                      'data-ravz-part': 'toolbar-button',
                      onClick: handleRemove,
                    },
                    createElement(KitIcon, { name: 'unlink', size: 16 }),
                    ' ',
                    themeCtx.messages['link.remove'],
                  )
                : null,
              createElement(
                'button',
                {
                  type: 'button',
                  'data-ravz-part': 'toolbar-button',
                  onClick: closeAndReturnFocus,
                },
                themeCtx.messages['link.cancel'],
              ),
            ),
          ),
    ),
  );
}
LinkPopover.displayName = 'LinkPopover';
