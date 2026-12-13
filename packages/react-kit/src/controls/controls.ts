"use client";

/**
 * Styled Layer 2 Control Compositions built strictly over `@ravz/react` headless primitives
 * (`@ravz/react-kit/src/controls/controls.ts`, §10.1, §10.10, ADR-K04).
 */

import {
  createElement,
  forwardRef,
  type ForwardedRef,
  type MouseEvent,
  type ReactElement,
  type ReactNode,
} from 'react';
import type { IconName } from '@ravz/icons';
import {
  MenuContent,
  MenuItem,
  MenuSeparator,
  ToolbarButton,
  ToolbarDropdown,
  ToolbarToggle,
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@ravz/react';
import { KitIcon } from '../icons/icons';
import type { ToggleActiveState } from '../toolbar/resolve';

function preventFocusSteal(ev: MouseEvent<HTMLElement>): void {
  // Prevent pointer/touch press on toolbar chrome from collapsing selection or dismissing mobile keyboard (§10.1 Rule 5)
  ev.preventDefault();
}

/** @public */
export interface KitButtonProps {
  readonly label: string;
  readonly icon?: IconName | undefined;
  readonly shortcutHint?: string | null | undefined;
  readonly disabled?: boolean | undefined;
  readonly disabledReason?: string | null | undefined;
  readonly className?: string | undefined;
  readonly part?: 'toolbar-button' | 'toolbar-overflow' | undefined;
  readonly onSelect: () => void;
  readonly children?: ReactNode | undefined;
}

/** @public */
export const KitButton = forwardRef<HTMLButtonElement, KitButtonProps>(function KitButtonInner(
  props: KitButtonProps,
  ref: ForwardedRef<HTMLButtonElement>,
): ReactElement {
  const {
    label,
    icon,
    shortcutHint,
    disabled = false,
    disabledReason,
    className,
    part = 'toolbar-button',
    onSelect,
    children,
  } = props;

  const tooltipText = disabled && disabledReason
    ? `${label} — ${disabledReason}`
    : shortcutHint
      ? `${label} (${shortcutHint})`
      : label;

  const buttonNode = createElement(
    ToolbarButton,
    {
      ref,
      className,
      disabled,
      focusableWhenDisabled: true,
      'aria-label': disabled && disabledReason ? `${label}: ${disabledReason}` : label,
      'data-ravz-part': part,
      'data-disabled': disabled ? 'true' : undefined,
      title: tooltipText,
      onMouseDown: preventFocusSteal,
      onClick: () => {
        if (!disabled) onSelect();
      },
    },
    icon ? createElement(KitIcon, { name: icon, size: 18 }) : null,
    children,
  );

  return createElement(
    Tooltip,
    null,
    createElement(TooltipTrigger, { asChild: true }, buttonNode),
    createElement(
      TooltipContent,
      { 'data-ravz-part': 'tooltip' },
      tooltipText,
    ),
  );
});
KitButton.displayName = 'KitButton';

/** @public */
export interface KitToggleProps {
  readonly label: string;
  readonly icon?: IconName | undefined;
  readonly shortcutHint?: string | null | undefined;
  readonly activeState: ToggleActiveState;
  readonly disabled?: boolean | undefined;
  readonly disabledReason?: string | null | undefined;
  readonly className?: string | undefined;
  readonly onToggle: () => void;
  readonly children?: ReactNode | undefined;
}

/** @public */
export const KitToggle = forwardRef<HTMLButtonElement, KitToggleProps>(function KitToggleInner(
  props: KitToggleProps,
  ref: ForwardedRef<HTMLButtonElement>,
): ReactElement {
  const {
    label,
    icon,
    shortcutHint,
    activeState,
    disabled = false,
    disabledReason,
    className,
    onToggle,
    children,
  } = props;

  const pressed = activeState === 'on';
  const ariaPressed: boolean | 'mixed' = activeState === 'mixed' ? 'mixed' : pressed;
  const tooltipText = disabled && disabledReason
    ? `${label} — ${disabledReason}`
    : shortcutHint
      ? `${label} (${shortcutHint})`
      : label;

  const toggleNode = createElement(
    ToolbarToggle,
    {
      ref,
      className,
      pressed,
      disabled,
      focusableWhenDisabled: true,
      'aria-pressed': ariaPressed,
      'aria-label': disabled && disabledReason ? `${label}: ${disabledReason}` : label,
      'data-ravz-part': 'toolbar-button',
      'data-state': activeState,
      'data-active': pressed ? 'true' : undefined,
      'data-disabled': disabled ? 'true' : undefined,
      title: tooltipText,
      onMouseDown: preventFocusSteal,
      onPressedChange: () => {
        if (!disabled) onToggle();
      },
    },
    icon ? createElement(KitIcon, { name: icon, size: 18 }) : null,
    children,
  );

  return createElement(
    Tooltip,
    null,
    createElement(TooltipTrigger, { asChild: true }, toggleNode),
    createElement(
      TooltipContent,
      { 'data-ravz-part': 'tooltip' },
      tooltipText,
    ),
  );
});
KitToggle.displayName = 'KitToggle';

/** @public */
export interface KitDropdownOption {
  readonly id: string;
  readonly label: string;
  readonly icon?: IconName | undefined;
  readonly active?: boolean | undefined;
  readonly disabled?: boolean | undefined;
  readonly disabledReason?: string | null | undefined;
  readonly shortcutHint?: string | null | undefined;
  readonly onSelect: () => void;
}

/** @public */
export interface KitDropdownProps {
  readonly label: string;
  readonly currentLabel: string;
  readonly icon?: IconName | undefined;
  readonly disabled?: boolean | undefined;
  readonly disabledReason?: string | null | undefined;
  readonly options: readonly KitDropdownOption[];
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
  readonly className?: string | undefined;
  readonly menuClassName?: string | undefined;
}

/** @public */
export function KitDropdown(props: KitDropdownProps): ReactElement {
  const {
    label,
    currentLabel,
    icon,
    disabled = false,
    disabledReason,
    options,
    portalContainer,
    className,
    menuClassName,
  } = props;

  return createElement(
    ToolbarDropdown,
    {
      triggerLabel:
        disabled && disabledReason ? `${label}: ${disabledReason}` : `${label}: ${currentLabel}`,
      disabled,
      triggerChildren: createElement(
        'span',
        { className, 'data-ravz-part': 'toolbar-button', 'data-disabled': disabled ? 'true' : undefined },
        icon ? createElement(KitIcon, { name: icon, size: 16 }) : null,
        ' ',
        currentLabel,
        ' ',
        createElement(KitIcon, { name: 'chevron-down', size: 14 }),
      ),
      contentProps: {
        className: menuClassName,
        portalContainer,
        'data-ravz-part': 'menu',
      },
    },
    ...options.map((opt) =>
      createElement(
        MenuItem,
        {
          key: opt.id,
          disabled: opt.disabled,
          'aria-label':
            opt.disabled && opt.disabledReason ? `${opt.label}: ${opt.disabledReason}` : opt.label,
          'data-ravz-part': 'menu-item',
          'data-active': opt.active ? 'true' : undefined,
          'data-disabled': opt.disabled ? 'true' : undefined,
          onSelect: () => {
            if (!opt.disabled) opt.onSelect();
          },
        },
        createElement(
          'span',
          null,
          opt.icon ? createElement(KitIcon, { name: opt.icon, size: 16 }) : null,
          ' ',
          opt.label,
        ),
        opt.active ? createElement(KitIcon, { name: 'check', size: 14 }) : opt.shortcutHint ?? null,
      ),
    ),
  );
}
KitDropdown.displayName = 'KitDropdown';

/** @public */
export interface KitSwatchOption {
  readonly id: string;
  readonly label: string;
  readonly cssVar: string;
}

/** @public */
export interface KitSwatchesProps {
  readonly label: string;
  readonly options: readonly KitSwatchOption[];
  readonly selectedId?: string | undefined;
  readonly onSelect: (id: string) => void;
}

/**
 * Simple token-backed swatch selector (`§4 Out of scope` allows simple token swatches).
 * @public
 */
export function KitSwatches(props: KitSwatchesProps): ReactElement {
  return createElement(
    'div',
    { role: 'radiogroup', 'aria-label': props.label, 'data-ravz-part': 'toolbar-group' },
    ...props.options.map((opt) =>
      createElement(
        'button',
        {
          key: opt.id,
          type: 'button',
          role: 'radio',
          'aria-checked': props.selectedId === opt.id,
          'aria-label': opt.label,
          'data-ravz-part': 'toolbar-button',
          'data-active': props.selectedId === opt.id ? 'true' : undefined,
          style: { backgroundColor: `var(${opt.cssVar})` },
          onMouseDown: preventFocusSteal,
          onClick: () => props.onSelect(opt.id),
        },
        props.selectedId === opt.id ? createElement(KitIcon, { name: 'check', size: 12 }) : null,
      ),
    ),
  );
}
KitSwatches.displayName = 'KitSwatches';

export { MenuSeparator };
