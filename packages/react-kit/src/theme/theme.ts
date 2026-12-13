"use client";

/**
 * Runtime Theming, Scoped `ThemeProvider`, and CSSOM `createTheme` (`@ravz/react-kit`, §6.4, ADR-K01, ADR-K02).
 *
 * - Built-in themes (`light`, `dark`, `high-contrast`, `high-contrast-light`, `system`) are pure CSS.
 * - Custom themes via `createTheme` validate against `@ravz/tokens` and apply custom properties strictly
 *   via CSSOM (`element.style.setProperty`), never via `<style>` injection or inline HTML strings.
 */

import {
  createContext,
  createElement,
  useContext,
  useEffect,
  useMemo,
  useRef,
  type ReactElement,
  type ReactNode,
} from 'react';
import {
  validateCustomThemeTokens,
  type BuiltinThemeName,
  type PartialThemeTokens,
  type RavzTokenMode,
  type ThemeContrastWarning,
} from '@ravz/tokens';
import { resolveMessages } from '../i18n/format';
import type { KitMessages, PartialKitMessages } from '../i18n/messages';

/** @public */
export type ThemeName = BuiltinThemeName | (string & {});

/** @public */
export interface ThemeDefinition {
  readonly name: string;
  readonly extends: RavzTokenMode;
  readonly tokens: PartialThemeTokens;
  readonly cssVariables: Readonly<Record<string, string>>;
  readonly contrastWarnings: readonly ThemeContrastWarning[];
}

/** @public */
export interface CreateThemeOptions {
  readonly name: string;
  readonly extends?: RavzTokenMode | undefined;
  readonly tokens: PartialThemeTokens;
}

/**
 * Creates a validated custom theme definition (`§6.4`, `ADR-K01`).
 * Rejects unknown tokens, invalid values, and alias cycles with a clear Error.
 * Warns in development when an overridden pairing falls below WCAG 2.2 AA contrast.
 * @public
 */
export function createTheme(options: CreateThemeOptions): ThemeDefinition {
  const name = options.name.trim();
  if (!name || !/^[a-zA-Z0-9_-]+$/.test(name)) {
    throw new Error(`createTheme: invalid theme name '${options.name}' (use alphanumeric, '-', or '_')`);
  }
  const baseMode: RavzTokenMode = options.extends ?? 'light';
  const validation = validateCustomThemeTokens(
    options.tokens as Readonly<Record<string, unknown>>,
    baseMode,
  );
  if (!validation.valid) {
    throw new Error(`createTheme('${name}') validation failed: ${validation.errors.join('; ')}`);
  }
  if (validation.warnings.length > 0 && typeof console !== 'undefined') {
    for (const w of validation.warnings) {
      console.warn(`[ravz/theme:${name}] ${w.detail}`);
    }
  }
  return Object.freeze({
    name,
    extends: baseMode,
    tokens: Object.freeze({ ...options.tokens }),
    cssVariables: validation.cssVariables,
    contrastWarnings: validation.warnings,
  });
}

/** @public */
export function isThemeDefinition(value: unknown): value is ThemeDefinition {
  return (
    typeof value === 'object' &&
    value !== null &&
    'name' in value &&
    'cssVariables' in value &&
    typeof (value as ThemeDefinition).name === 'string'
  );
}

/**
 * Applies a built-in or custom `ThemeDefinition` to a root or portal element strictly via
 * `data-ravz-theme` and CSSOM `style.setProperty` (`§6.4`, `§16.2`).
 * @public
 */
export function applyThemeToElement(
  el: HTMLElement | null,
  theme: ThemeName | ThemeDefinition,
  previousCustomVars?: readonly string[],
): readonly string[] {
  if (!el) return previousCustomVars ?? Object.freeze([]);
  if (previousCustomVars) {
    for (const cssVar of previousCustomVars) {
      el.style.removeProperty(cssVar);
    }
  }
  if (isThemeDefinition(theme)) {
    el.setAttribute('data-ravz-theme', theme.extends);
    el.setAttribute('data-ravz-custom-theme', theme.name);
    const applied: string[] = [];
    for (const [cssVar, val] of Object.entries(theme.cssVariables)) {
      el.style.setProperty(cssVar, val);
      applied.push(cssVar);
    }
    return Object.freeze(applied);
  }
  el.setAttribute('data-ravz-theme', theme);
  el.removeAttribute('data-ravz-custom-theme');
  return Object.freeze([]);
}

/** @public */
export interface KitThemeContextValue {
  readonly theme: ThemeName | ThemeDefinition;
  readonly themeAttr: string;
  readonly dir: 'ltr' | 'rtl' | 'auto';
  readonly locale: string;
  readonly messages: KitMessages;
  readonly portalContainer: HTMLElement | null;
}

const DEFAULT_THEME_CONTEXT: KitThemeContextValue = Object.freeze({
  theme: 'light',
  themeAttr: 'light',
  dir: 'ltr',
  locale: 'en',
  messages: resolveMessages(),
  portalContainer: null,
});

const KitThemeContext = createContext<KitThemeContextValue>(DEFAULT_THEME_CONTEXT);

/** @public */
export function useKitTheme(): KitThemeContextValue {
  return useContext(KitThemeContext);
}

/** @public */
export interface ThemeProviderProps {
  readonly theme?: ThemeName | ThemeDefinition | undefined;
  readonly dir?: 'ltr' | 'rtl' | 'auto' | undefined;
  readonly locale?: string | undefined;
  readonly messages?: PartialKitMessages | undefined;
  readonly portalContainer?: HTMLElement | null | undefined;
  readonly className?: string | undefined;
  readonly children?: ReactNode | undefined;
}

/**
 * Scoped theme, direction, and localization provider for composed or complete Ravz editors (`§6.4`, `§11.7`).
 * Multiple `<ThemeProvider>` trees with different themes coexist cleanly on one page.
 * @public
 */
export function ThemeProvider(props: ThemeProviderProps): ReactElement {
  const parent = useContext(KitThemeContext);
  const theme = props.theme ?? parent.theme;
  const dir = props.dir ?? parent.dir;
  const locale = props.locale ?? parent.locale;
  const portalContainer = props.portalContainer !== undefined ? props.portalContainer : parent.portalContainer;
  const messages = useMemo(
    () => (props.messages ? resolveMessages({ ...parent.messages, ...props.messages }) : parent.messages),
    [parent.messages, props.messages],
  );
  const themeAttr = isThemeDefinition(theme) ? theme.extends : theme;

  const wrapperRef = useRef<HTMLDivElement | null>(null);
  const appliedVarsRef = useRef<readonly string[]>([]);

  useEffect(() => {
    appliedVarsRef.current = applyThemeToElement(wrapperRef.current, theme, appliedVarsRef.current);
  }, [theme]);

  const ctxVal = useMemo<KitThemeContextValue>(
    () =>
      Object.freeze({
        theme,
        themeAttr,
        dir,
        locale,
        messages,
        portalContainer,
      }),
    [theme, themeAttr, dir, locale, messages, portalContainer],
  );

  return createElement(
    KitThemeContext.Provider,
    { value: ctxVal },
    createElement(
      'div',
      {
        ref: wrapperRef,
        className: props.className,
        dir,
        lang: locale,
        'data-ravz-theme': themeAttr,
        'data-dir': dir,
      },
      props.children,
    ),
  );
}
ThemeProvider.displayName = 'ThemeProvider';
