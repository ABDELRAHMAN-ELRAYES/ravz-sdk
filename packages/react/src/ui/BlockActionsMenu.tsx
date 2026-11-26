import { memo, useEffect } from 'react';
import type { ActiveBlockMenuState } from '../store/InteractionStore';
import { useEditorTheme } from '../theme/ThemeContext';
import { TURN_INTO_SPECS } from '../constants/menus';
import type { BlockActionItem } from '../types/ui';
import type { BlockIdString, CommandInput } from '../types/wire';

export type { BlockActionItem };

export interface BlockActionsMenuProps {
  readonly state: ActiveBlockMenuState | null;
  readonly selectedBlockIds: readonly BlockIdString[];
  readonly convertibleTargets: readonly string[];
  readonly customActions?: readonly BlockActionItem[] | undefined;
  readonly onDispatch: (cmd: CommandInput) => void;
  readonly onCopyBlock: (blockIds: readonly BlockIdString[]) => void;
  readonly onClose: () => void;
}

export const BlockActionsMenu = memo(function BlockActionsMenu(props: BlockActionsMenuProps) {
  const {
    state,
    selectedBlockIds,
    convertibleTargets,
    customActions,
    onDispatch,
    onCopyBlock,
    onClose,
  } = props;
  const theme = useEditorTheme();

  useEffect(() => {
    if (!state) return;
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        onClose();
      }
    };
    const onPointerDown = (ev: MouseEvent) => {
      const target = ev.target as HTMLElement | null;
      if (target && target.closest('[data-ravz-block-menu="true"]')) return;
      onClose();
    };
    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('mousedown', onPointerDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('mousedown', onPointerDown);
    };
  }, [onClose, state]);

  if (!state) return null;

  const targetIds =
    selectedBlockIds.length > 0 && selectedBlockIds.includes(state.blockId)
      ? [...selectedBlockIds]
      : [state.blockId];
  const allowedTurnInto = TURN_INTO_SPECS.filter((s) => convertibleTargets.includes(s.newType));

  const viewportH = typeof window !== 'undefined' ? window.innerHeight : 800;
  const viewportW = typeof window !== 'undefined' ? window.innerWidth : 1200;
  const top = Math.max(12, Math.min(viewportH - 360, state.anchorRect.bottom + 4));
  const left = Math.max(12, Math.min(viewportW - 250, state.anchorRect.left + 26));

  const itemStyle = (danger = false) => ({
    width: '100%',
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'space-between',
    padding: '6px 10px',
    border: 'none',
    borderRadius: theme.radii.sm,
    backgroundColor: 'transparent',
    color: danger ? theme.colors.danger : theme.colors.textPrimary,
    fontSize: 13,
    textAlign: 'start' as const,
    cursor: 'pointer',
  });

  return (
    <div
      role="menu"
      aria-label="Block actions"
      data-ravz-block-menu="true"
      onMouseDown={(ev) => ev.preventDefault()}
      style={{
        position: 'fixed',
        top,
        left,
        width: 236,
        maxHeight: 350,
        overflowY: 'auto',
        zIndex: 1250,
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
      {targetIds.length > 1 ? (
        <div style={{ padding: '4px 10px', fontSize: 11, color: theme.colors.accent, fontWeight: 600 }}>
          {targetIds.length} blocks selected
        </div>
      ) : null}

      <button
        type="button"
        role="menuitem"
        data-ravz-block-action="duplicate"
        style={itemStyle()}
        onClick={() => {
          onDispatch({ type: 'DuplicateBlocks', blockIds: targetIds });
          onClose();
        }}
      >
        <span>Duplicate</span>
        <span style={{ color: theme.colors.textMuted, fontSize: 11 }}>⌘D</span>
      </button>

      <button
        type="button"
        role="menuitem"
        data-ravz-block-action="copy"
        style={itemStyle()}
        onClick={() => {
          onCopyBlock(targetIds);
          onClose();
        }}
      >
        <span>Copy</span>
        <span style={{ color: theme.colors.textMuted, fontSize: 11 }}>⌘C</span>
      </button>

      {targetIds.length === 1 ? (
        <>
          <button
            type="button"
            role="menuitem"
            data-ravz-block-action="move-up"
            style={itemStyle()}
            onClick={() => {
              onDispatch({ type: 'MoveBlockUp', blockId: state.blockId });
              onClose();
            }}
          >
            <span>Move up</span>
          </button>
          <button
            type="button"
            role="menuitem"
            data-ravz-block-action="move-down"
            style={itemStyle()}
            onClick={() => {
              onDispatch({ type: 'MoveBlockDown', blockId: state.blockId });
              onClose();
            }}
          >
            <span>Move down</span>
          </button>
          <button
            type="button"
            role="menuitem"
            data-ravz-block-action="indent"
            style={itemStyle()}
            onClick={() => {
              onDispatch({ type: 'IndentBlock', blockId: state.blockId });
              onClose();
            }}
          >
            <span>Indent</span>
            <span style={{ color: theme.colors.textMuted, fontSize: 11 }}>Tab</span>
          </button>
          <button
            type="button"
            role="menuitem"
            data-ravz-block-action="outdent"
            style={itemStyle()}
            onClick={() => {
              onDispatch({ type: 'OutdentBlock', blockId: state.blockId });
              onClose();
            }}
          >
            <span>Outdent</span>
            <span style={{ color: theme.colors.textMuted, fontSize: 11 }}>⇧Tab</span>
          </button>
        </>
      ) : null}

      {allowedTurnInto.length > 0 ? (
        <>
          <div
            style={{
              borderTop: `1px solid ${theme.colors.border}`,
              margin: '4px 0',
            }}
          />
          <div
            style={{
              padding: '4px 10px 2px',
              fontSize: 11,
              fontWeight: 600,
              color: theme.colors.textMuted,
              textTransform: 'uppercase',
            }}
          >
            Turn into
          </div>
          {allowedTurnInto.map((spec) => (
            <button
              key={spec.id}
              type="button"
              role="menuitem"
              data-ravz-block-action={spec.id}
              style={itemStyle()}
              onClick={() => {
                if (targetIds.length > 1) {
                  onDispatch({
                    type: 'TransformBlocks',
                    blockIds: targetIds,
                    newType: spec.newType,
                    ...(spec.newProperties ? { newProperties: spec.newProperties } : {}),
                    childPolicy: 'LiftToParent',
                  });
                } else {
                  onDispatch({
                    type: 'ChangeBlockType',
                    blockId: state.blockId,
                    newType: spec.newType,
                    ...(spec.newProperties ? { newProperties: spec.newProperties } : {}),
                    childPolicy: 'LiftToParent',
                  });
                }
                onClose();
              }}
            >
              <span>{spec.label}</span>
            </button>
          ))}
        </>
      ) : null}

      {customActions && customActions.length > 0 ? (
        <>
          <div style={{ borderTop: `1px solid ${theme.colors.border}`, margin: '4px 0' }} />
          {customActions.map((act) => (
            <button
              key={act.id}
              type="button"
              role="menuitem"
              style={itemStyle(act.danger === true)}
              onClick={() => {
                onDispatch(act.createCommand(state.blockId));
                onClose();
              }}
            >
              <span>{act.label}</span>
            </button>
          ))}
        </>
      ) : null}

      <div style={{ borderTop: `1px solid ${theme.colors.border}`, margin: '4px 0' }} />
      <button
        type="button"
        role="menuitem"
        data-ravz-block-action="delete"
        style={itemStyle(true)}
        onClick={() => {
          onDispatch({ type: 'DeleteBlocks', blockIds: targetIds });
          onClose();
        }}
      >
        <span>Delete</span>
        <span style={{ fontSize: 11, opacity: 0.75 }}>Del</span>
      </button>
    </div>
  );
});
