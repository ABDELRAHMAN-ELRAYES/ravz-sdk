"use client";

/**
 * Single Reusable Color Picker Panel (`@ravz/react-kit/src/surfaces/color-picker.ts`).
 *
 * Used across SelectionToolbar, BlockMenu, and TableAxisMenu so every color modal shares
 * one consistent rounded-square tile grid (`Recently used`, `Text color`, `Background color`)
 * and allows combining BOTH text color and background color without auto-closing.
 */

import { createElement, useState, type ReactElement } from 'react';
import { getRecentColors, recordRecentColor, SEMANTIC_COLORS } from './color-palette';

export interface ColorPickerPanelProps {
  readonly activeTextColor?: string | undefined;
  readonly activeBgColor?: string | undefined;
  readonly onSelectTextColor: (colorId: string) => void;
  readonly onSelectBgColor: (colorId: string) => void;
  readonly className?: string | undefined;
}

export function ColorPickerPanel(props: ColorPickerPanelProps): ReactElement {
  const {
    activeTextColor = 'default',
    activeBgColor = 'default',
    onSelectTextColor,
    onSelectBgColor,
    className,
  } = props;
  const [, bump] = useState(0);
  const recent = getRecentColors();

  const pickText = (id: string): void => {
    recordRecentColor('text', id);
    bump((n) => n + 1);
    onSelectTextColor(id);
  };

  const pickBg = (id: string): void => {
    recordRecentColor('bg', id);
    bump((n) => n + 1);
    onSelectBgColor(id);
  };

  return createElement(
    'div',
    {
      role: 'dialog',
      'aria-label': 'Colors',
      className,
      'data-ravz-part': 'color-popover',
      onMouseDown: (ev: { preventDefault(): void }) => ev.preventDefault(),
    },
    recent.length > 0
      ? createElement(
          'div',
          { 'data-ravz-swatch-section': 'true' },
          createElement('div', { 'data-ravz-swatch-title': 'true' }, 'Recently used'),
          createElement(
            'div',
            { 'data-ravz-swatch-grid': 'true' },
            ...recent.map((rc) => {
              const entry = SEMANTIC_COLORS.find((c) => c.id === rc.id);
              if (!entry) return null;
              const isSelected =
                rc.kind === 'text' ? activeTextColor === rc.id : activeBgColor === rc.id;
              return createElement(
                'button',
                {
                  key: `rec-${rc.kind}-${rc.id}`,
                  type: 'button',
                  title: rc.kind === 'text' ? entry.textLabel : entry.bgLabel,
                  'aria-label': rc.kind === 'text' ? entry.textLabel : entry.bgLabel,
                  'aria-pressed': isSelected ? 'true' : 'false',
                  'data-ravz-swatch': rc.kind,
                  'data-selected': isSelected ? 'true' : undefined,
                  style:
                    rc.kind === 'text'
                      ? { color: entry.textSwatch }
                      : { backgroundColor: entry.bgSwatch },
                  onClick: () => (rc.kind === 'text' ? pickText(rc.id) : pickBg(rc.id)),
                },
                rc.kind === 'text' ? 'A' : '',
              );
            }),
          ),
        )
      : null,
    createElement(
      'div',
      { 'data-ravz-swatch-section': 'true' },
      createElement('div', { 'data-ravz-swatch-title': 'true' }, 'Text color'),
      createElement(
        'div',
        { 'data-ravz-swatch-grid': 'true' },
        ...SEMANTIC_COLORS.map((c) => {
          const isSelected = (activeTextColor || 'default') === c.id;
          return createElement(
            'button',
            {
              key: `tc-${c.id}`,
              type: 'button',
              title: c.textLabel,
              'aria-label': c.textLabel,
              'aria-pressed': isSelected ? 'true' : 'false',
              'data-ravz-swatch': 'text',
              'data-selected': isSelected ? 'true' : undefined,
              style: { color: c.textSwatch },
              onClick: () => pickText(c.id),
            },
            'A',
          );
        }),
      ),
    ),
    createElement(
      'div',
      { 'data-ravz-swatch-section': 'true' },
      createElement('div', { 'data-ravz-swatch-title': 'true' }, 'Background color'),
      createElement(
        'div',
        { 'data-ravz-swatch-grid': 'true' },
        ...SEMANTIC_COLORS.map((c) => {
          const isSelected = (activeBgColor || 'default') === c.id;
          return createElement(
            'button',
            {
              key: `bg-${c.id}`,
              type: 'button',
              title: c.bgLabel,
              'aria-label': c.bgLabel,
              'aria-pressed': isSelected ? 'true' : 'false',
              'data-ravz-swatch': 'bg',
              'data-selected': isSelected ? 'true' : undefined,
              'data-default': c.id === 'default' ? 'true' : undefined,
              style: { backgroundColor: c.bgSwatch },
              onClick: () => pickBg(c.id),
            },
            '',
          );
        }),
      ),
    ),
  );
}
ColorPickerPanel.displayName = 'ColorPickerPanel';
