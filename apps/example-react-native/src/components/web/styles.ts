import type { CSSProperties } from 'react';
import type { EditorTheme } from '@ravz/react';

export function headerBtnStyle(theme: EditorTheme): CSSProperties {
  return {
    padding: '4px 10px',
    borderRadius: 6,
    border: `1px solid ${theme.colors.border}`,
    backgroundColor: theme.colors.background,
    color: theme.colors.textPrimary,
    fontSize: 12,
    fontWeight: 500,
    cursor: 'pointer',
  };
}
