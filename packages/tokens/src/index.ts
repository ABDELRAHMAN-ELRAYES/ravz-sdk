/**
 * `@ravz/tokens` Public Entrypoint (`ADR-K01`, Phase 7 §6).
 *
 * Exports generated three-layer design tokens, CSS custom property maps,
 * forced-colors mappings, WCAG contrast pairings, and pure runtime validation
 * helpers for `createTheme`. Zero external dependencies.
 */

import {
  RAVZ_COMPONENT_TOKENS,
  RAVZ_CONTRAST_PAIRINGS,
  RAVZ_FORCED_COLORS,
  RAVZ_TOKEN_CATEGORIES,
  RAVZ_TOKEN_CSS_VARS,
  RAVZ_TOKENS,
  TOKEN_MODES,
  type BuiltinThemeName,
  type ComponentTokenName,
  type ContrastPairingSpec,
  type PartialThemeTokens,
  type RavzTokenMode,
  type SemanticTokenName,
  type ThemeTokens,
  type TokenCssVar,
  type TokenName,
} from './generated';

export {
  RAVZ_COMPONENT_TOKENS,
  RAVZ_CONTRAST_PAIRINGS,
  RAVZ_FORCED_COLORS,
  RAVZ_TOKEN_CATEGORIES,
  RAVZ_TOKEN_CSS_VARS,
  RAVZ_TOKENS,
  TOKEN_MODES,
  type BuiltinThemeName,
  type ComponentTokenName,
  type ContrastPairingSpec,
  type PartialThemeTokens,
  type RavzTokenMode,
  type SemanticTokenName,
  type ThemeTokens,
  type TokenCssVar,
  type TokenName,
};

/** @public */
export interface ParsedRgbaColor {
  readonly r: number;
  readonly g: number;
  readonly b: number;
  readonly a: number;
}

/** @public */
export interface ThemeContrastWarning {
  readonly pairingId: string;
  readonly ratio: number;
  readonly required: number;
  readonly detail: string;
}

/** @public */
export interface ThemeValidationResult {
  readonly valid: boolean;
  readonly errors: readonly string[];
  readonly warnings: readonly ThemeContrastWarning[];
  readonly cssVariables: Readonly<Record<string, string>>;
}

/**
 * Parses a hex (`#RRGGBB`) or `rgb(...)` / `rgba(...)` CSS color string.
 * Returns `null` if invalid.
 * @public
 */
export function parseCssColor(raw: string): ParsedRgbaColor | null {
  const s = raw.trim();
  const hexMatch = /^#([0-9A-Fa-f]{6})$/.exec(s);
  if (hexMatch && hexMatch[1]) {
    const hex = hexMatch[1];
    return {
      r: parseInt(hex.slice(0, 2), 16),
      g: parseInt(hex.slice(2, 4), 16),
      b: parseInt(hex.slice(4, 6), 16),
      a: 1,
    };
  }
  const rgbMatch = /^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([0-9.]+)\s*)?\)$/.exec(s);
  if (rgbMatch && rgbMatch[1] && rgbMatch[2] && rgbMatch[3]) {
    const r = Number(rgbMatch[1]);
    const g = Number(rgbMatch[2]);
    const b = Number(rgbMatch[3]);
    const a = rgbMatch[4] !== undefined ? Number(rgbMatch[4]) : 1;
    if (r <= 255 && g <= 255 && b <= 255 && Number.isFinite(a) && a >= 0 && a <= 1) {
      return { r, g, b, a };
    }
  }
  return null;
}

function compositeRgba(fg: ParsedRgbaColor, bg: ParsedRgbaColor): ParsedRgbaColor {
  const alpha = fg.a + bg.a * (1 - fg.a);
  if (alpha === 0) return { r: 0, g: 0, b: 0, a: 0 };
  return {
    r: (fg.r * fg.a + bg.r * bg.a * (1 - fg.a)) / alpha,
    g: (fg.g * fg.a + bg.g * bg.a * (1 - fg.a)) / alpha,
    b: (fg.b * fg.a + bg.b * bg.a * (1 - fg.a)) / alpha,
    a: alpha,
  };
}

function relativeLuminance(rgb: ParsedRgbaColor): number {
  const channel = (c: number): number => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * channel(rgb.r) + 0.7152 * channel(rgb.g) + 0.0722 * channel(rgb.b);
}

/**
 * Computes the WCAG 2.2 contrast ratio between two CSS color strings (`1` to `21`).
 * Supports translucent foreground or background composited over `compositeOver` (defaults to `#FFFFFF`).
 * Returns `null` if any supplied color string cannot be parsed.
 * @public
 */
export function computeContrastRatio(
  foreground: string,
  background: string,
  compositeOver = '#FFFFFF',
): number | null {
  const base = parseCssColor(compositeOver);
  const rawBg = parseCssColor(background);
  const rawFg = parseCssColor(foreground);
  if (!base || !rawBg || !rawFg) return null;

  const opaqueBg = rawBg.a < 1 ? compositeRgba(rawBg, base) : rawBg;
  const opaqueFg = rawFg.a < 1 ? compositeRgba(rawFg, opaqueBg) : rawFg;
  const l1 = relativeLuminance(opaqueFg);
  const l2 = relativeLuminance(opaqueBg);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return Number(((lighter + 0.05) / (darker + 0.05)).toFixed(2));
}

function isValidTokenCategoryValue(category: string, val: unknown): boolean {
  if (category === 'color') {
    return typeof val === 'string' && parseCssColor(val) !== null;
  }
  if (
    category === 'spacing' ||
    category === 'sizing' ||
    category === 'radius' ||
    category === 'borderWidth'
  ) {
    return typeof val === 'number' && Number.isFinite(val) && val >= 0;
  }
  if (category === 'layer') {
    return typeof val === 'number' && Number.isInteger(val);
  }
  if (category === 'motion') {
    return (
      (typeof val === 'number' && Number.isFinite(val) && val >= 0) ||
      (typeof val === 'string' && val.trim().length > 0)
    );
  }
  if (category === 'opacity') {
    if (typeof val === 'number') return Number.isFinite(val) && val >= 0 && val <= 1;
    if (typeof val === 'string') {
      const n = Number(val);
      return Number.isFinite(n) && n >= 0 && n <= 1;
    }
    return false;
  }
  if (category === 'typography') {
    return (
      (typeof val === 'string' && val.trim().length > 0) ||
      (typeof val === 'number' && Number.isFinite(val) && val > 0)
    );
  }
  if (category === 'shadow') {
    return typeof val === 'string' && val.trim().length > 0;
  }
  return false;
}

function formatCssTokenValue(category: string, val: string | number): string {
  if (typeof val === 'number') {
    if (category === 'layer' || category === 'opacity') return String(val);
    if (category === 'motion') return `${val}ms`;
    return `${val}px`;
  }
  return val;
}

/**
 * Validates a partial custom theme token override map against the token schema,
 * detects unknown tokens, invalid values, and alias cycles, converts to CSSOM
 * custom property assignments, and checks WCAG contrast pairings.
 * @public
 */
export function validateCustomThemeTokens(
  overrides: Readonly<Record<string, unknown>>,
  baseMode: RavzTokenMode = 'light',
): ThemeValidationResult {
  const errors: string[] = [];
  const warnings: ThemeContrastWarning[] = [];
  const cssVariables: Record<string, string> = {};

  const knownCategories = RAVZ_TOKEN_CATEGORIES as Readonly<Record<string, string>>;
  const knownCssVars = RAVZ_TOKEN_CSS_VARS as Readonly<Record<string, string>>;

  // Resolve alias references (`{tokenName}`) with cycle detection
  const resolvedOverrides: Record<string, string | number> = {};
  const resolveToken = (key: string, trail: readonly string[]): string | number | undefined => {
    if (!(key in knownCategories)) {
      errors.push(`Unknown token '${key}'`);
      return undefined;
    }
    const raw = overrides[key];
    if (typeof raw === 'string' && raw.startsWith('{') && raw.endsWith('}')) {
      const targetKey = raw.slice(1, -1).trim();
      if (trail.includes(targetKey)) {
        errors.push(`Circular token alias detected: ${[...trail, targetKey].join(' -> ')}`);
        return undefined;
      }
      if (targetKey in overrides) {
        return resolveToken(targetKey, [...trail, targetKey]);
      }
      const baseSem = RAVZ_TOKENS[baseMode] as Readonly<Record<string, string | number>>;
      const baseComp = RAVZ_COMPONENT_TOKENS[baseMode] as Readonly<Record<string, string | number>>;
      if (targetKey in baseSem) return baseSem[targetKey];
      if (targetKey in baseComp) return baseComp[targetKey];
      errors.push(`Missing alias target '${targetKey}' referenced by '${key}'`);
      return undefined;
    }
    return raw as string | number;
  };

  for (const key of Object.keys(overrides).sort()) {
    const category = knownCategories[key];
    if (!category) {
      errors.push(`Unknown token '${key}'`);
      continue;
    }
    const resolved = resolveToken(key, [key]);
    if (resolved === undefined) continue;
    if (!isValidTokenCategoryValue(category, resolved)) {
      errors.push(`Invalid ${category} value for token '${key}': ${JSON.stringify(resolved)}`);
      continue;
    }
    resolvedOverrides[key] = resolved;
    const cssVar = knownCssVars[key];
    if (cssVar) {
      cssVariables[cssVar] = formatCssTokenValue(category, resolved);
    }
  }

  // Merge with base mode to evaluate contrast warnings
  if (errors.length === 0) {
    const merged: Record<string, string | number> = {
      ...(RAVZ_TOKENS[baseMode] as Readonly<Record<string, string | number>>),
      ...resolvedOverrides,
    };
    const isHighContrast = baseMode.startsWith('high-contrast');
    for (const pairing of RAVZ_CONTRAST_PAIRINGS) {
      if (pairing.exempt) continue;
      if (
        !(pairing.foreground in resolvedOverrides) &&
        !(pairing.background in resolvedOverrides) &&
        (!pairing.compositeOver || !(pairing.compositeOver in resolvedOverrides))
      ) {
        continue;
      }
      const fg = String(merged[pairing.foreground]);
      const bg = String(merged[pairing.background]);
      const over = pairing.compositeOver ? String(merged[pairing.compositeOver]) : '#FFFFFF';
      const ratio = computeContrastRatio(fg, bg, over);
      const required = isHighContrast ? pairing.highContrastMinRatio : pairing.minRatio;
      if (ratio !== null && ratio < required) {
        warnings.push({
          pairingId: pairing.id,
          ratio,
          required,
          detail: `Low contrast for '${pairing.id}': ${ratio}:1 (recommended >= ${required}:1)`,
        });
      }
    }
  }

  return Object.freeze({
    valid: errors.length === 0,
    errors: Object.freeze(errors),
    warnings: Object.freeze(warnings),
    cssVariables: Object.freeze(cssVariables),
  });
}

/** @public */
export type TokensExportTier = 'stable' | 'experimental' | 'internal';

/** @public */
export const TOKENS_EXPORT_MANIFEST: ReadonlyArray<{
  readonly symbol: string;
  readonly tier: TokensExportTier;
}> = Object.freeze([
  { symbol: 'TOKEN_MODES', tier: 'stable' },
  { symbol: 'RAVZ_TOKENS', tier: 'stable' },
  { symbol: 'RAVZ_COMPONENT_TOKENS', tier: 'stable' },
  { symbol: 'RAVZ_TOKEN_CSS_VARS', tier: 'stable' },
  { symbol: 'RAVZ_TOKEN_CATEGORIES', tier: 'stable' },
  { symbol: 'RAVZ_FORCED_COLORS', tier: 'stable' },
  { symbol: 'RAVZ_CONTRAST_PAIRINGS', tier: 'stable' },
  { symbol: 'parseCssColor', tier: 'stable' },
  { symbol: 'computeContrastRatio', tier: 'stable' },
  { symbol: 'validateCustomThemeTokens', tier: 'stable' },
  { symbol: 'TOKENS_EXPORT_MANIFEST', tier: 'stable' },
]);
