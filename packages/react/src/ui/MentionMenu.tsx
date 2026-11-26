import { memo, useEffect, useMemo, useState } from 'react';
import type { ActiveMentionMenuState } from '../store/InteractionStore';
import { useEditorTheme } from '../theme/ThemeContext';
import { DEFAULT_MENTION_ITEMS, filterMentionItems } from './mentionItems';
import type { MentionCandidateItem } from './mentionItems';

export { DEFAULT_MENTION_ITEMS, filterMentionItems } from './mentionItems';
export type { MentionCandidateItem } from './mentionItems';

export interface MentionMenuProps {
  readonly state: ActiveMentionMenuState | null;
  readonly items?: readonly MentionCandidateItem[] | undefined;
  readonly onSelectMention: (item: MentionCandidateItem, state: ActiveMentionMenuState) => void;
  readonly onClose: () => void;
}

export const MentionMenu = memo(function MentionMenu(props: MentionMenuProps) {
  const { state, items = DEFAULT_MENTION_ITEMS, onSelectMention, onClose } = props;
  const theme = useEditorTheme();
  const [activeIndex, setActiveIndex] = useState(0);

  const filtered = useMemo(() => {
    if (!state) return [];
    return filterMentionItems(items, state.query);
  }, [items, state]);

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
        setActiveIndex((i) => (i + 1) % filtered.length);
      } else if (ev.key === 'ArrowUp') {
        ev.preventDefault();
        ev.stopPropagation();
        setActiveIndex((i) => (i - 1 + filtered.length) % filtered.length);
      } else if (ev.key === 'Enter' || ev.key === 'Tab') {
        const chosen = filtered[activeIndex] ?? filtered[0];
        if (chosen) {
          ev.preventDefault();
          ev.stopPropagation();
          onSelectMention(chosen, state);
        }
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [activeIndex, filtered, onClose, onSelectMention, state]);

  if (!state) return null;

  const viewportH = typeof window !== 'undefined' ? window.innerHeight : 800;
  const viewportW = typeof window !== 'undefined' ? window.innerWidth : 1200;
  const top = Math.min(viewportH - 240, state.anchorRect.bottom + 6);
  const left = Math.max(12, Math.min(viewportW - 280, state.anchorRect.left));

  return (
    <div
      role="listbox"
      aria-label="Mention suggestions"
      data-ravz-mention-menu="true"
      onMouseDown={(ev) => ev.preventDefault()}
      style={{
        position: 'fixed',
        top,
        left,
        width: 264,
        maxHeight: 230,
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
        Mention Person or Page
      </div>
      {filtered.length === 0 ? (
        <div style={{ padding: '8px', fontSize: 13, color: theme.colors.textMuted }}>
          No matches for &ldquo;@{state.query}&rdquo;
        </div>
      ) : (
        filtered.map((item, idx) => {
          const active = idx === activeIndex;
          return (
            <button
              key={item.id}
              type="button"
              role="option"
              aria-selected={active}
              data-ravz-mention-item={item.id}
              onMouseEnter={() => setActiveIndex(idx)}
              onClick={() => onSelectMention(item, state)}
              style={{
                width: '100%',
                display: 'flex',
                alignItems: 'center',
                gap: 8,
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
                  width: 24,
                  height: 24,
                  borderRadius: 999,
                  backgroundColor: theme.colors.accent,
                  color: theme.colors.accentText,
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  fontSize: 11,
                  fontWeight: 700,
                  flexShrink: 0,
                }}
              >
                {item.label.slice(0, 1).toUpperCase()}
              </span>
              <span style={{ minWidth: 0, flex: 1 }}>
                <span style={{ display: 'block', fontSize: 13, fontWeight: 500 }}>{item.label}</span>
                {item.subtitle ? (
                  <span style={{ display: 'block', fontSize: 11, color: theme.colors.textMuted }}>
                    {item.subtitle}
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
