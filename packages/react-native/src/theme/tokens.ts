export type ThemeMode = 'light' | 'dark';

export interface EditorThemeColors {
  readonly background: string;
  readonly surface: string;
  readonly surfaceElevated: string;
  readonly textPrimary: string;
  readonly textSecondary: string;
  readonly textMuted: string;
  readonly accent: string;
  readonly accentText: string;
  readonly border: string;
  readonly selectionFill: string;
  readonly inlineCodeBg: string;
  readonly inlineCodeText: string;
  readonly codeBlockBg: string;
  readonly calloutBg: string;
  readonly quoteBorder: string;
  readonly danger: string;
  readonly link: string;
}

export interface EditorThemeTypography {
  readonly bodyFontFamily: string;
  readonly monoFontFamily: string;
  readonly bodySize: number;
  readonly bodyLineHeight: number;
  readonly h1Size: number;
  readonly h1LineHeight: number;
  readonly h2Size: number;
  readonly h2LineHeight: number;
  readonly h3Size: number;
  readonly h3LineHeight: number;
  readonly codeSize: number;
  readonly codeLineHeight: number;
  readonly captionSize: number;
}

export interface EditorThemeSpacing {
  readonly xs: number;
  readonly sm: number;
  readonly md: number;
  readonly lg: number;
  readonly xl: number;
  readonly blockGap: number;
  readonly indentStep: number;
}

export interface EditorThemeRadii {
  readonly sm: number;
  readonly md: number;
  readonly lg: number;
  readonly pill: number;
}

export interface EditorThemeToolbar {
  readonly height: number;
  readonly iconSize: number;
  readonly activeItemBg: string;
  readonly inactiveItemText: string;
}

export interface EditorTheme {
  readonly mode: ThemeMode;
  readonly colors: EditorThemeColors;
  readonly typography: EditorThemeTypography;
  readonly spacing: EditorThemeSpacing;
  readonly radii: EditorThemeRadii;
  readonly toolbar: EditorThemeToolbar;
}

/** Scales typography tokens proportionally for iOS/Android Dynamic Type font scaling (`A11Y-001`). */
export function scaleThemeForDynamicType(theme: EditorTheme, fontScale: number): EditorTheme {
  const clamped = Math.max(0.8, Math.min(2.2, fontScale));
  const t = theme.typography;
  const s = (n: number) => Math.round(n * clamped * 10) / 10;
  return {
    ...theme,
    typography: {
      ...t,
      bodySize: s(t.bodySize),
      bodyLineHeight: s(t.bodyLineHeight),
      h1Size: s(t.h1Size),
      h1LineHeight: s(t.h1LineHeight),
      h2Size: s(t.h2Size),
      h2LineHeight: s(t.h2LineHeight),
      h3Size: s(t.h3Size),
      h3LineHeight: s(t.h3LineHeight),
      codeSize: s(t.codeSize),
      codeLineHeight: s(t.codeLineHeight),
      captionSize: s(t.captionSize),
    },
  };
}
