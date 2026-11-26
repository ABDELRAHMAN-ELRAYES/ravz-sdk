import { createContext, useContext } from 'react';
import { lightTheme } from './lightTheme';
import type { EditorTheme } from './tokens';

export const ThemeContext = createContext<EditorTheme>(lightTheme);

export function useEditorTheme(): EditorTheme {
  return useContext(ThemeContext);
}
