import { RavzSdkError } from '../types/wire';
import type {
  EditorTheme,
  EditorThemeColors,
  EditorThemeRadii,
  EditorThemeSpacing,
  EditorThemeToolbar,
  EditorThemeTypography,
  ThemeMode,
} from './tokens';

/**
 * Partial override bag accepted by {@link createTheme} for overriding individual theme tokens.
 */
export interface EditorThemeOverrides {
  readonly mode?: ThemeMode | undefined;
  readonly colors?: Partial<EditorThemeColors> | undefined;
  readonly typography?: Partial<EditorThemeTypography> | undefined;
  readonly spacing?: Partial<EditorThemeSpacing> | undefined;
  readonly radii?: Partial<EditorThemeRadii> | undefined;
  readonly toolbar?: Partial<EditorThemeToolbar> | undefined;
}

const POSITIVE_TYPOGRAPHY_KEYS: ReadonlyArray<keyof EditorThemeTypography> = [
  'bodySize',
  'bodyLineHeight',
  'h1Size',
  'h1LineHeight',
  'h2Size',
  'h2LineHeight',
  'h3Size',
  'h3LineHeight',
  'codeSize',
  'codeLineHeight',
  'captionSize',
];

function validateNonEmptyString(path: string, value: unknown): string {
  if (typeof value !== 'string' || value.trim().length === 0) {
    throw new RavzSdkError(
      'THM-INVALID-TOKEN',
      `Theme token '${path}' must be a non-empty string`,
    );
  }
  return value;
}

function validateNumberToken(path: string, value: unknown, min: number): number {
  if (typeof value !== 'number' || !Number.isFinite(value) || value < min) {
    throw new RavzSdkError(
      'THM-INVALID-TOKEN',
      `Theme token '${path}' must be a finite number >= ${min}`,
    );
  }
  return value;
}

/**
 * Derives a validated immutable {@link EditorTheme} by merging partial token overrides over `base`.
 *
 * @throws `RavzSdkError` with code `'THM-INVALID-TOKEN'` if any color, font, spacing, radius,
 * or mode token violates schema bounds.
 */
export function createTheme(
  base: EditorTheme,
  overrides?: EditorThemeOverrides,
): EditorTheme {
  if (!overrides) {
    return base;
  }
  const mode = overrides.mode ?? base.mode;
  if (mode !== 'light' && mode !== 'dark') {
    throw new RavzSdkError(
      'THM-INVALID-TOKEN',
      `Theme token 'mode' must be 'light' or 'dark'`,
    );
  }

  const colors: EditorThemeColors = { ...base.colors, ...(overrides.colors ?? {}) };
  for (const [k, v] of Object.entries(colors)) {
    validateNonEmptyString(`colors.${k}`, v);
  }

  const typography: EditorThemeTypography = {
    ...base.typography,
    ...(overrides.typography ?? {}),
  };
  validateNonEmptyString('typography.bodyFontFamily', typography.bodyFontFamily);
  validateNonEmptyString('typography.monoFontFamily', typography.monoFontFamily);
  for (const key of POSITIVE_TYPOGRAPHY_KEYS) {
    validateNumberToken(`typography.${key}`, typography[key], 1);
  }

  const spacing: EditorThemeSpacing = { ...base.spacing, ...(overrides.spacing ?? {}) };
  for (const [k, v] of Object.entries(spacing)) {
    validateNumberToken(`spacing.${k}`, v, 0);
  }

  const radii: EditorThemeRadii = { ...base.radii, ...(overrides.radii ?? {}) };
  for (const [k, v] of Object.entries(radii)) {
    validateNumberToken(`radii.${k}`, v, 0);
  }

  const toolbar: EditorThemeToolbar = { ...base.toolbar, ...(overrides.toolbar ?? {}) };
  validateNumberToken('toolbar.height', toolbar.height, 1);
  validateNumberToken('toolbar.iconSize', toolbar.iconSize, 1);
  validateNonEmptyString('toolbar.activeItemBg', toolbar.activeItemBg);
  validateNonEmptyString('toolbar.inactiveItemText', toolbar.inactiveItemText);

  return { mode, colors, typography, spacing, radii, toolbar };
}
