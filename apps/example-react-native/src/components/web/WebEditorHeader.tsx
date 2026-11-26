import type { EditorTheme, RavzEditor } from '@ravz/react';
import { headerBtnStyle } from './styles';

export interface WebEditorHeaderProps {
  readonly editor: RavzEditor;
  readonly theme: EditorTheme;
  readonly revision: number;
  readonly docChangesCount: number;
  readonly saveStatus: string;
  readonly locked: boolean;
  readonly dark: boolean;
  readonly onSaveToHost: () => void;
  readonly onReloadFromHost: () => void;
  readonly onExportJson: () => void;
  readonly onSelectScalePreset: (preset: string) => void;
  readonly onToggleLock: () => void;
  readonly onToggleDark: () => void;
}

export function WebEditorHeader(props: WebEditorHeaderProps) {
  const {
    editor,
    theme,
    revision,
    docChangesCount,
    saveStatus,
    locked,
    dark,
    onSaveToHost,
    onReloadFromHost,
    onExportJson,
    onSelectScalePreset,
    onToggleLock,
    onToggleDark,
  } = props;

  return (
    <header
      style={{
        display: 'flex',
        flexWrap: 'wrap',
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: 10,
        padding: '8px 18px',
        borderBottom: `1px solid ${theme.colors.border}`,
        backgroundColor: theme.colors.surface,
        fontSize: 12.5,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
        <strong style={{ fontSize: 13.5 }}>Ravz SDK</strong>
        <span data-testid="status-revision" style={{ color: theme.colors.textMuted }}>
          rev {revision} · {editor.getRootIds().length} root blocks · docChanges {docChangesCount}
        </span>
        <span
          data-testid="status-persistence"
          style={{
            padding: '2px 8px',
            borderRadius: 999,
            backgroundColor: theme.colors.selectionFill,
            color: theme.colors.accent,
            fontWeight: 500,
          }}
        >
          {saveStatus}
        </span>
      </div>

      <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
        <button
          type="button"
          data-testid="btn-undo"
          disabled={!editor.canUndo()}
          onClick={() => editor.undo()}
          style={headerBtnStyle(theme)}
        >
          Undo
        </button>
        <button
          type="button"
          data-testid="btn-redo"
          disabled={!editor.canRedo()}
          onClick={() => editor.redo()}
          style={headerBtnStyle(theme)}
        >
          Redo
        </button>
        <button
          type="button"
          data-testid="btn-save-host"
          onClick={onSaveToHost}
          style={{
            ...headerBtnStyle(theme),
            backgroundColor: theme.colors.accent,
            color: theme.colors.accentText,
            borderColor: theme.colors.accent,
          }}
        >
          Save Host DB
        </button>
        <button
          type="button"
          data-testid="btn-reload-host"
          onClick={onReloadFromHost}
          style={headerBtnStyle(theme)}
        >
          Reload Host DB
        </button>
        <button
          type="button"
          data-testid="btn-export-json"
          onClick={onExportJson}
          style={headerBtnStyle(theme)}
        >
          Export JSON
        </button>
        <select
          aria-label="Load scale preset"
          data-testid="select-scale"
          defaultValue="showcase"
          onChange={(ev) => onSelectScalePreset(ev.currentTarget.value)}
          style={headerBtnStyle(theme)}
        >
          <option value="showcase">Showcase (20 blocks)</option>
          <option value="100">100 Blocks</option>
          <option value="1000">1,000 Blocks</option>
          <option value="5000">5,000 Blocks</option>
          <option value="10000">10,000 Blocks</option>
        </select>
        <button
          type="button"
          data-testid="btn-toggle-lock"
          onClick={onToggleLock}
          style={headerBtnStyle(theme)}
        >
          {locked ? 'Unlock' : 'Lock (Read-Only)'}
        </button>
        <button
          type="button"
          data-testid="btn-toggle-theme"
          onClick={onToggleDark}
          style={headerBtnStyle(theme)}
        >
          {dark ? 'Light' : 'Dark'}
        </button>
      </div>
    </header>
  );
}
