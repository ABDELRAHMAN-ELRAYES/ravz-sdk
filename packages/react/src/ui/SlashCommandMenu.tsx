import { memo, useEffect, useMemo, useState } from 'react';
import type { ActiveSlashMenuState } from '../store/InteractionStore';
import { useEditorTheme } from '../theme/ThemeContext';
import { BUILTIN_SLASH_ITEMS, filterSlashItems } from './slashItems';
import type { SlashCommandItem } from './slashItems';

export { BUILTIN_SLASH_ITEMS, filterSlashItems } from './slashItems';
export type { SlashCommandItem } from './slashItems';

export interface SlashCommandMenuProps {
  readonly state: ActiveSlashMenuState | null;
  readonly customItems?: readonly SlashCommandItem[] | undefined;
  readonly onExecuteItem: (item: SlashCommandItem, state: ActiveSlashMenuState) => void;
  readonly onClose: () => void;
}

export const SlashCommandMenu = memo(function SlashCommandMenu(props: SlashCommandMenuProps) {
  const { state, customItems, onExecuteItem, onClose } = props;
  const theme = useEditorTheme();
  const [activeIndex, setActiveIndex] = useState(0);

  const filtered = useMemo(() => {
    if (!state) return [];
    const all = customItems ? [...BUILTIN_SLASH_ITEMS, ...customItems] : BUILTIN_SLASH_ITEMS;
    return filterSlashItems(all, state.query);
  }, [customItems, state]);

  useEffect(() => {
    setActiveIndex(0);
  }, [state?.query, state?.blockId]);

  useEffect(() => {
    if (!state) return;
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        onClose();
        return;
      }
      if (filtered.length === 0) return;
      if (ev.key === 'ArrowDown') {
        ev.preventDefault();
        ev.stopPropagation();
        setActiveIndex((idx) => (idx + 1) % filtered.length);
      } else if (ev.key === 'ArrowUp') {
        ev.preventDefault();
        ev.stopPropagation();
        setActiveIndex((idx) => (idx - 1 + filtered.length) % filtered.length);
      } else if (ev.key === 'Enter' || ev.key === 'Tab') {
        const chosen = filtered[activeIndex] ?? filtered[0];
        if (chosen) {
          ev.preventDefault();
          ev.stopPropagation();
          onExecuteItem(chosen, state);
        }
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [activeIndex, filtered, onClose, onExecuteItem, state]);

  if (!state) return null;

  const viewportH = typeof window !== 'undefined' ? window.innerHeight : 800;
  const viewportW = typeof window !== 'undefined' ? window.innerWidth : 1200;
  const menuHeight = 310;
  const placeAbove = state.anchorRect.bottom + menuHeight + 16 > viewportH && state.anchorRect.top > menuHeight;
  const top = placeAbove
    ? Math.max(8, state.anchorRect.top - menuHeight - 6)
    : Math.min(viewportH - menuHeight - 8, state.anchorRect.bottom + 6);
  const left = Math.max(12, Math.min(viewportW - 310, state.anchorRect.left));

  return (
    <div
      role="menu"
      aria-label="Slash commands"
      data-ravz-slash-menu="true"
      onMouseDown={(ev) => ev.preventDefault()}
      style={{
        position: 'fixed',
        top,
        left,
        width: 296,
        maxHeight: menuHeight,
        overflowY: 'auto',
        zIndex: 1200,
        backgroundColor: theme.colors.surfaceElevated,
        border: `1px solid ${theme.colors.border}`,
        borderRadius: theme.radii.md,
        boxShadow:
          theme.mode === 'dark'
            ? '0 12px 32px rgba(0, 0, 0, 0.55)'
            : '0 10px 28px rgba(15, 23, 42, 0.14)',
        padding: 6,
      }}
    >
      <div
        style={{
          fontSize: 11,
          fontWeight: 600,
          textTransform: 'uppercase',
          letterSpacing: '0.04em',
          color: theme.colors.textMuted,
          padding: '4px 8px 6px',
        }}
      >
        Basic & Custom Blocks
      </div>
      {filtered.length === 0 ? (
        <div style={{ padding: '10px 8px', fontSize: 13, color: theme.colors.textMuted }}>
          No matching blocks for &ldquo;/{state.query}&rdquo;
        </div>
      ) : (
        filtered.map((item, idx) => {
          const active = idx === activeIndex;
          return (
            <button
              key={item.id}
              type="button"
              role="menuitem"
              data-ravz-slash-item={item.id}
              onMouseEnter={() => setActiveIndex(idx)}
              onClick={() => onExecuteItem(item, state)}
              style={{
                width: '100%',
                display: 'flex',
                alignItems: 'center',
                gap: 10,
                padding: '6px 8px',
                border: 'none',
                borderRadius: theme.radii.sm,
                backgroundColor: active ? theme.colors.surface : 'transparent',
                color: theme.colors.textPrimary,
                textAlign: 'start',
                cursor: 'pointer',
              }}
            >
              <span
                style={{
                  width: 30,
                  height: 30,
                  borderRadius: 6,
                  border: `1px solid ${theme.colors.border}`,
                  backgroundColor: theme.colors.background,
                  color: theme.colors.textSecondary,
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  fontSize: 12,
                  fontWeight: 600,
                  flexShrink: 0,
                }}
              >
                {item.icon ?? '•'}
              </span>
              <span style={{ minWidth: 0, flex: 1 }}>
                <span style={{ display: 'block', fontSize: 13.5, fontWeight: 500 }}>
                  {item.label}
                </span>
                {item.description ? (
                  <span
                    style={{
                      display: 'block',
                      fontSize: 11.5,
                      color: theme.colors.textMuted,
                      whiteSpace: 'nowrap',
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                    }}
                  >
                    {item.description}
                  </span>
                ) : null}
              </span>
            </button>
          );
        })
      )}
    </div>
  );
});
