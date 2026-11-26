import type { EditorTheme } from '@ravz/react';
import { headerBtnStyle } from './styles';

export interface ExportJsonModalProps {
  readonly json: string;
  readonly theme: EditorTheme;
  readonly onClose: () => void;
}

export function ExportJsonModal({ json, theme, onClose }: ExportJsonModalProps) {
  return (
    <div
      data-testid="export-modal"
      style={{
        position: 'fixed',
        inset: 0,
        backgroundColor: 'rgba(15, 23, 42, 0.5)',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        zIndex: 2000,
      }}
    >
      <div
        style={{
          width: 'min(720px, 92vw)',
          maxHeight: '80vh',
          display: 'flex',
          flexDirection: 'column',
          gap: 10,
          padding: 18,
          borderRadius: 12,
          backgroundColor: theme.colors.surfaceElevated,
          border: `1px solid ${theme.colors.border}`,
        }}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <strong>Exported Canonical JSON (schemaVersion: 1)</strong>
          <button
            type="button"
            data-testid="btn-close-export"
            onClick={onClose}
            style={headerBtnStyle(theme)}
          >
            Close
          </button>
        </div>
        <textarea
          readOnly
          data-testid="export-json-textarea"
          value={json}
          style={{
            width: '100%',
            height: 360,
            fontFamily: theme.typography.monoFontFamily,
            fontSize: 12,
            padding: 10,
            borderRadius: 8,
            border: `1px solid ${theme.colors.border}`,
            backgroundColor: theme.colors.background,
            color: theme.colors.textPrimary,
          }}
        />
      </div>
    </div>
  );
}
