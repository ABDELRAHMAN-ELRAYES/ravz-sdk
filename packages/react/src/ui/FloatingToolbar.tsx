import { memo, useEffect, useState } from 'react';
import type { EditorStore } from '../store/EditorStore';
import { useSelection, useToolbarState } from '../store/hooks';
import { COLOR_SWATCHES } from '../theme/colorTokens';
import { useEditorTheme } from '../theme/ThemeContext';
import type { CommandInput } from '../types/wire';
import { INLINE_MARKS, type ToolbarItemSpec } from './toolbar/toolbarSpec';

export type { ToolbarItemSpec };

export interface FloatingToolbarProps {
  readonly store: EditorStore;
  readonly dispatchCommand: (cmd: CommandInput) => void;
  readonly customItems?: readonly ToolbarItemSpec[] | undefined;
}

export const FloatingToolbar = memo(function FloatingToolbar(props: FloatingToolbarProps) {
  const { store, dispatchCommand, customItems } = props;
  const theme = useEditorTheme();
  const selection = useSelection(store);
  const toolbar = useToolbarState(store);

  const [coords, setCoords] = useState<{ top: number; left: number } | null>(null);
  const [linkEditing, setLinkEditing] = useState(false);
  const [linkDraft, setLinkDraft] = useState('https://');
  const [colorPaletteOpen, setColorPaletteOpen] = useState(false);

  const isRangeActive = toolbar.mode !== 'readOnly' && selection.kind === 'textRange';

  useEffect(() => {
    if (!isRangeActive || typeof window === 'undefined') {
      setCoords(null);
      setLinkEditing(false);
      setColorPaletteOpen(false);
      return;
    }

    const updateRect = () => {
      const winSel = window.getSelection();
      if (!winSel || winSel.rangeCount === 0 || winSel.isCollapsed) {
        setCoords(null);
        return;
      }
      const rect = winSel.getRangeAt(0).getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) return;
      const vw = window.innerWidth;
      const top = Math.max(8, rect.top - 46);
      const left = Math.max(12, Math.min(vw - 380, rect.left + rect.width / 2 - 175));
      setCoords({ top, left });
    };

    updateRect();
    window.addEventListener('scroll', updateRect, true);
    window.addEventListener('resize', updateRect);
    return () => {
      window.removeEventListener('scroll', updateRect, true);
      window.removeEventListener('resize', updateRect);
    };
  }, [isRangeActive, selection]);

  if (!isRangeActive || !coords) return null;

  const partialMarks = toolbar.partialMarks ?? [];
  const activeLink = toolbar.activeMarks.find((m) => m.type === 'link');
  const focusBlockId = selection.kind === 'textRange' ? selection.focus.blockId : null;

  return (
    <div
      role="toolbar"
      aria-label="Formatting options"
      data-ravz-floating-toolbar="true"
      onMouseDown={(ev) => {
        // Keep browser text selection intact unless interacting with the URL input field
        if ((ev.target as HTMLElement).tagName !== 'INPUT') {
          ev.preventDefault();
        }
      }}
      style={{
        position: 'fixed',
        top: coords.top,
        left: coords.left,
        zIndex: 1300,
        display: 'flex',
        alignItems: 'center',
        gap: 2,
        padding: '4px 6px',
        borderRadius: theme.radii.md,
        backgroundColor: theme.colors.surfaceElevated,
        border: `1px solid ${theme.colors.border}`,
        boxShadow:
          theme.mode === 'dark'
            ? '0 10px 28px rgba(0, 0, 0, 0.6)'
            : '0 8px 24px rgba(15, 23, 42, 0.14)',
      }}
    >
      {focusBlockId ? (
        <select
          aria-label="Turn block into"
          defaultValue=""
          onChange={(ev) => {
            const val = ev.target.value;
            if (!val) return;
            ev.target.value = '';
            if (val === 'h1' || val === 'h2' || val === 'h3') {
              const level = val === 'h1' ? 1 : val === 'h2' ? 2 : 3;
              dispatchCommand({
                type: 'ChangeBlockType',
                blockId: focusBlockId,
                newType: 'core.heading',
                newProperties: { level },
                childPolicy: 'LiftToParent',
              });
            } else {
              dispatchCommand({
                type: 'ChangeBlockType',
                blockId: focusBlockId,
                newType: val,
                childPolicy: 'LiftToParent',
              });
            }
          }}
          style={{
            border: 'none',
            background: 'transparent',
            color: theme.colors.textSecondary,
            fontSize: 12.5,
            fontWeight: 500,
            padding: '4px 6px',
            cursor: 'pointer',
            outline: 'none',
          }}
        >
          <option value="" disabled>
            Turn into
          </option>
          <option value="core.paragraph">Text</option>
          <option value="h1">Heading 1</option>
          <option value="h2">Heading 2</option>
          <option value="h3">Heading 3</option>
          <option value="core.todo_item">To-do</option>
          <option value="core.bullet_list_item">Bulleted list</option>
          <option value="core.numbered_list_item">Numbered list</option>
          <option value="core.quote">Quote</option>
          <option value="core.callout">Callout</option>
        </select>
      ) : null}

      <div style={{ width: 1, height: 18, backgroundColor: theme.colors.border, margin: '0 2px' }} />

      {INLINE_MARKS.map((item) => {
        const active = toolbar.activeMarks.some((m) => m.type === item.mark);
        const partial = !active && partialMarks.some((m) => m.type === item.mark);
        return (
          <button
            key={item.mark}
            type="button"
            title={item.title}
            aria-label={`Toggle ${item.mark}`}
            aria-pressed={active}
            data-ravz-toolbar-mark={item.mark}
            onClick={() => dispatchCommand({ type: 'ToggleMark', mark: item.mark })}
            style={{
              minWidth: 28,
              height: 28,
              padding: '0 6px',
              border: 'none',
              borderRadius: theme.radii.sm,
              backgroundColor: active ? theme.toolbar.activeItemBg : 'transparent',
              borderBottom: partial ? `2px solid ${theme.colors.accent}` : 'none',
              color: active || partial ? theme.colors.accent : theme.colors.textPrimary,
              fontWeight: 700,
              fontStyle: item.fontStyle ?? 'normal',
              textDecoration: item.textDecoration ?? 'none',
              fontSize: 13,
              cursor: 'pointer',
            }}
          >
            {item.label}
          </button>
        );
      })}

      <button
        type="button"
        title="Link"
        aria-label="Link"
        data-ravz-toolbar-mark="link"
        onClick={() => {
          if (activeLink && activeLink.type === 'link') {
            dispatchCommand({ type: 'RemoveLink' });
            setLinkEditing(false);
          } else {
            setLinkDraft('https://');
            setLinkEditing((v) => !v);
            setColorPaletteOpen(false);
          }
        }}
        style={{
          height: 28,
          padding: '0 7px',
          border: 'none',
          borderRadius: theme.radii.sm,
          backgroundColor: activeLink ? theme.toolbar.activeItemBg : 'transparent',
          color: activeLink ? theme.colors.accent : theme.colors.textPrimary,
          fontSize: 12.5,
          fontWeight: 500,
          cursor: 'pointer',
        }}
      >
        {activeLink ? 'Unlink' : 'Link'}
      </button>

      <button
        type="button"
        title="Text & Highlight Color"
        aria-label="Color palette"
        data-ravz-toolbar-color="trigger"
        onClick={() => {
          setColorPaletteOpen((v) => !v);
          setLinkEditing(false);
        }}
        style={{
          height: 28,
          padding: '0 7px',
          border: 'none',
          borderRadius: theme.radii.sm,
          backgroundColor: colorPaletteOpen ? theme.toolbar.activeItemBg : 'transparent',
          color: theme.colors.textPrimary,
          fontSize: 13,
          fontWeight: 600,
          cursor: 'pointer',
        }}
      >
        A▾
      </button>

      {customItems?.map((item) => {
        const active = item.isActive ? item.isActive(toolbar) : false;
        const disabled = item.isDisabled ? item.isDisabled(toolbar) : false;
        return (
          <button
            key={item.id}
            type="button"
            disabled={disabled}
            aria-label={item.accessibilityLabel ?? item.label}
            onClick={() => dispatchCommand(item.command)}
            style={{
              height: 28,
              padding: '0 7px',
              border: 'none',
              borderRadius: theme.radii.sm,
              backgroundColor: active ? theme.toolbar.activeItemBg : 'transparent',
              color: disabled
                ? theme.colors.textMuted
                : active
                  ? theme.colors.accent
                  : theme.colors.textPrimary,
              fontSize: 12.5,
              fontWeight: 500,
              cursor: disabled ? 'default' : 'pointer',
            }}
          >
            {item.label}
          </button>
        );
      })}

      {linkEditing ? (
        <div
          style={{
            position: 'absolute',
            top: 38,
            left: 0,
            display: 'flex',
            gap: 6,
            padding: 6,
            borderRadius: theme.radii.md,
            backgroundColor: theme.colors.surfaceElevated,
            border: `1px solid ${theme.colors.border}`,
            boxShadow: '0 8px 24px rgba(15, 23, 42, 0.16)',
          }}
        >
          <input
            type="url"
            value={linkDraft}
            placeholder="https://example.com"
            autoFocus
            onChange={(ev) => setLinkDraft(ev.target.value)}
            onKeyDown={(ev) => {
              if (ev.key === 'Enter') {
                ev.preventDefault();
                dispatchCommand({ type: 'ApplyLink', href: linkDraft.trim() });
                setLinkEditing(false);
              } else if (ev.key === 'Escape') {
                setLinkEditing(false);
              }
            }}
            style={{
              width: 210,
              padding: '4px 8px',
              borderRadius: theme.radii.sm,
              border: `1px solid ${theme.colors.border}`,
              backgroundColor: theme.colors.background,
              color: theme.colors.textPrimary,
              fontSize: 12.5,
            }}
          />
          <button
            type="button"
            onClick={() => {
              dispatchCommand({ type: 'ApplyLink', href: linkDraft.trim() });
              setLinkEditing(false);
            }}
            style={{
              padding: '4px 10px',
              borderRadius: theme.radii.sm,
              border: 'none',
              backgroundColor: theme.colors.accent,
              color: theme.colors.accentText,
              fontSize: 12,
              fontWeight: 600,
              cursor: 'pointer',
            }}
          >
            Apply
          </button>
        </div>
      ) : null}

      {colorPaletteOpen ? (
        <div
          style={{
            position: 'absolute',
            top: 38,
            right: 0,
            width: 224,
            padding: 8,
            borderRadius: theme.radii.md,
            backgroundColor: theme.colors.surfaceElevated,
            border: `1px solid ${theme.colors.border}`,
            boxShadow: '0 8px 24px rgba(15, 23, 42, 0.16)',
          }}
        >
          <div style={{ fontSize: 11, color: theme.colors.textMuted, marginBottom: 4 }}>
            Text color
          </div>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 4, marginBottom: 8 }}>
            <button
              type="button"
              title="Default text"
              onClick={() => {
                dispatchCommand({ type: 'RemoveMark', mark: 'textColor' });
                setColorPaletteOpen(false);
              }}
              style={{
                width: 22,
                height: 22,
                borderRadius: 4,
                border: `1px solid ${theme.colors.border}`,
                background: 'transparent',
                color: theme.colors.textPrimary,
                fontSize: 11,
                cursor: 'pointer',
              }}
            >
              A
            </button>
            {COLOR_SWATCHES.map((sw) => (
              <button
                key={`tc-${sw.token}`}
                type="button"
                title={`${sw.label} text`}
                data-ravz-text-color={sw.token}
                onClick={() => {
                  dispatchCommand({
                    type: 'ApplyMark',
                    mark: { type: 'textColor', color: sw.token },
                  });
                  setColorPaletteOpen(false);
                }}
                style={{
                  width: 22,
                  height: 22,
                  borderRadius: 4,
                  border: `1px solid ${theme.colors.border}`,
                  background: 'transparent',
                  color: theme.mode === 'dark' ? sw.darkText : sw.lightText,
                  fontWeight: 700,
                  fontSize: 11,
                  cursor: 'pointer',
                }}
              >
                A
              </button>
            ))}
          </div>

          <div style={{ fontSize: 11, color: theme.colors.textMuted, marginBottom: 4 }}>
            Highlight
          </div>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 4 }}>
            <button
              type="button"
              title="Clear highlight"
              onClick={() => {
                dispatchCommand({ type: 'RemoveMark', mark: 'highlight' });
                setColorPaletteOpen(false);
              }}
              style={{
                width: 22,
                height: 22,
                borderRadius: 4,
                border: `1px solid ${theme.colors.border}`,
                background: 'transparent',
                color: theme.colors.textMuted,
                fontSize: 11,
                cursor: 'pointer',
              }}
            >
              ✕
            </button>
            {COLOR_SWATCHES.map((sw) => (
              <button
                key={`hl-${sw.token}`}
                type="button"
                title={`${sw.label} highlight`}
                data-ravz-highlight-color={sw.token}
                onClick={() => {
                  dispatchCommand({
                    type: 'ApplyMark',
                    mark: { type: 'highlight', color: sw.token },
                  });
                  setColorPaletteOpen(false);
                }}
                style={{
                  width: 22,
                  height: 22,
                  borderRadius: 4,
                  border: `1px solid ${theme.colors.border}`,
                  backgroundColor: theme.mode === 'dark' ? sw.darkBg : sw.lightBg,
                  cursor: 'pointer',
                }}
              />
            ))}
          </div>
        </div>
      ) : null}
    </div>
  );
});
