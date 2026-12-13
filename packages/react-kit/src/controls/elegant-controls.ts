"use client";

/**
 * Elegant Theme Controls & Document Meta Components (`@ravz/react-kit/src/controls/elegant-controls.ts`).
 * Composed strictly from `@ravz/react`, `@ravz/icons`, and `@ravz/tokens` CSS variables.
 */

import {
  createElement,
  type KeyboardEvent,
  type ReactElement,
  type ReactNode,
} from 'react';
import { useDocumentStats } from '@ravz/react';
import { KitIcon } from '../icons/icons';

/** @public */
export interface KitStepperProps {
  readonly value: number;
  readonly min?: number | undefined;
  readonly max?: number | undefined;
  readonly step?: number | undefined;
  readonly label: string;
  readonly formatValue?: ((value: number) => string) | undefined;
  readonly onChange: (next: number) => void;
  readonly disabled?: boolean | undefined;
  readonly className?: string | undefined;
}

/**
 * Segmented numeric stepper (`− value +`) with `role="spinbutton"` and full keyboard support.
 * @public
 */
export function KitStepper(props: KitStepperProps): ReactElement {
  const {
    value,
    min = 50,
    max = 200,
    step = 10,
    label,
    formatValue = (v) => String(v),
    onChange,
    disabled = false,
    className,
  } = props;

  const clamp = (n: number): number => Math.min(max, Math.max(min, n));

  const onKeyDown = (ev: KeyboardEvent<HTMLSpanElement>): void => {
    if (disabled) return;
    if (ev.key === 'ArrowUp' || ev.key === 'ArrowRight') {
      ev.preventDefault();
      onChange(clamp(value + step));
    } else if (ev.key === 'ArrowDown' || ev.key === 'ArrowLeft') {
      ev.preventDefault();
      onChange(clamp(value - step));
    } else if (ev.key === 'PageUp') {
      ev.preventDefault();
      onChange(clamp(value + step * 2));
    } else if (ev.key === 'PageDown') {
      ev.preventDefault();
      onChange(clamp(value - step * 2));
    } else if (ev.key === 'Home') {
      ev.preventDefault();
      onChange(min);
    } else if (ev.key === 'End') {
      ev.preventDefault();
      onChange(max);
    }
  };

  return createElement(
    'div',
    {
      'data-ravz-part': 'stepper',
      className,
      'aria-disabled': disabled ? 'true' : undefined,
    },
    createElement(
      'button',
      {
        type: 'button',
        disabled: disabled || value <= min,
        'aria-label': `Decrease ${label}`,
        onClick: () => onChange(clamp(value - step)),
      },
      createElement(KitIcon, { name: 'minus', size: 14 }),
    ),
    createElement(
      'span',
      {
        role: 'spinbutton',
        tabIndex: disabled ? -1 : 0,
        'aria-label': label,
        'aria-valuemin': min,
        'aria-valuemax': max,
        'aria-valuenow': value,
        'aria-valuetext': formatValue(value),
        onKeyDown,
      },
      formatValue(value),
    ),
    createElement(
      'button',
      {
        type: 'button',
        disabled: disabled || value >= max,
        'aria-label': `Increase ${label}`,
        onClick: () => onChange(clamp(value + step)),
      },
      createElement(KitIcon, { name: 'plus', size: 14 }),
    ),
  );
}

/** @public */
export interface KitModePillProps {
  readonly readOnly: boolean;
  readonly onToggle?: ((nextReadOnly: boolean) => void) | undefined;
  readonly editingLabel?: string | undefined;
  readonly viewingLabel?: string | undefined;
  readonly className?: string | undefined;
}

/**
 * Editing / Viewing mode indicator pill styled with the theme's active tint.
 * @public
 */
export function KitModePill(props: KitModePillProps): ReactElement {
  const {
    readOnly,
    onToggle,
    editingLabel = 'Editing',
    viewingLabel = 'Viewing',
    className,
  } = props;

  return createElement(
    'button',
    {
      type: 'button',
      'data-ravz-part': 'mode-pill',
      'data-active': readOnly ? 'false' : 'true',
      'aria-pressed': !readOnly,
      'aria-label': readOnly ? viewingLabel : editingLabel,
      className,
      disabled: !onToggle,
      onClick: onToggle ? () => onToggle(!readOnly) : undefined,
    },
    createElement(KitIcon, { name: readOnly ? 'eye' : 'pencil', size: 15 }),
    createElement('span', null, readOnly ? viewingLabel : editingLabel),
  );
}

/** @public */
export interface KitBadgeProps {
  readonly children: ReactNode;
  readonly showDot?: boolean | undefined;
  readonly className?: string | undefined;
}

/**
 * Compact neutral status badge for document header slots (e.g., "Draft", "Review").
 * @public
 */
export function KitBadge(props: KitBadgeProps): ReactElement {
  const { children, showDot = true, className } = props;
  return createElement(
    'span',
    { 'data-ravz-part': 'badge', className },
    showDot ? createElement(KitIcon, { name: 'badge-dot', size: 10 }) : null,
    children,
  );
}

/** @public */
export interface KitDocumentMetaProps {
  readonly extra?: ReactNode | undefined;
  readonly className?: string | undefined;
}

/**
 * Live document statistics bar ("412 words · 2 min read") backed by Layer 1 `useDocumentStats()`.
 * @public
 */
export function KitDocumentMeta(props: KitDocumentMetaProps): ReactElement {
  const stats = useDocumentStats();
  const wordLabel = stats.words === 1 ? '1 word' : `${stats.words} words`;
  const readLabel = stats.readingMinutes <= 1 ? '1 min read' : `${stats.readingMinutes} min read`;

  return createElement(
    'div',
    { 'data-ravz-part': 'meta', className: props.className },
    createElement('span', null, wordLabel),
    createElement('span', { 'aria-hidden': 'true' }, '·'),
    createElement('span', null, readLabel),
    props.extra ? createElement('span', { 'aria-hidden': 'true' }, '·') : null,
    props.extra ?? null,
  );
}
