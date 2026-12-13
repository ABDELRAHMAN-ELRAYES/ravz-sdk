import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const DEFAULT_INPUT = path.join(ROOT, 'contracts/tokens/tokens.json');
const DEFAULT_OUT_DIR = path.join(__dirname, 'generated');
const RUST_RENDER_TOKENS_PATH = path.join(ROOT, 'crates/ravz-render/src/style/tokens_generated.rs');
const PKG_TOKENS_SRC_DIR = path.join(ROOT, 'packages/tokens/src');
const GENERATOR_ID = 'tools/tokens-gen/generate.mjs@1.1.0';

const SYSTEM_COLORS = new Set([
  'Canvas',
  'CanvasText',
  'Highlight',
  'HighlightText',
  'LinkText',
  'GrayText',
  'ButtonFace',
  'ButtonText',
  'ButtonBorder',
  'Mark',
  'MarkText',
]);

export function toKebab(name) {
  return name.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
}

function toUpperSnake(name) {
  return name.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toUpperCase();
}

function lookupPath(rootObj, dotPath) {
  const parts = dotPath.split('.');
  let cur = rootObj;
  for (const part of parts) {
    if (cur === null || typeof cur !== 'object' || !(part in cur)) {
      return undefined;
    }
    cur = cur[part];
  }
  return cur;
}

export function validateValue(category, val, label) {
  if (category === 'color') {
    if (typeof val !== 'string' || !/^(#[0-9A-Fa-f]{6}|rgba?\([^)]+\))$/.test(val)) {
      throw new Error(`Invalid color token '${label}': ${JSON.stringify(val)}`);
    }
  } else if (
    category === 'spacing' ||
    category === 'sizing' ||
    category === 'radius' ||
    category === 'borderWidth'
  ) {
    if (typeof val !== 'number' || !Number.isFinite(val) || val < 0) {
      throw new Error(`Invalid ${category} token '${label}': ${JSON.stringify(val)}`);
    }
  } else if (category === 'layer') {
    if (typeof val !== 'number' || !Number.isInteger(val)) {
      throw new Error(`Invalid layer token '${label}': ${JSON.stringify(val)}`);
    }
  } else if (category === 'motion') {
    if (typeof val !== 'string' && (typeof val !== 'number' || !Number.isFinite(val) || val < 0)) {
      throw new Error(`Invalid motion token '${label}': ${JSON.stringify(val)}`);
    }
  } else if (category === 'opacity') {
    const num = typeof val === 'string' ? Number(val) : NaN;
    if (typeof val !== 'string' || !Number.isFinite(num) || num < 0 || num > 1) {
      throw new Error(`Invalid opacity token '${label}': ${JSON.stringify(val)}`);
    }
  } else if (category === 'typography') {
    if (typeof val !== 'string' && (typeof val !== 'number' || !Number.isFinite(val) || val <= 0)) {
      throw new Error(`Invalid typography token '${label}': ${JSON.stringify(val)}`);
    }
  } else if (category === 'shadow') {
    if (typeof val !== 'string' || val.trim().length === 0) {
      throw new Error(`Invalid shadow token '${label}': ${JSON.stringify(val)}`);
    }
  } else {
    throw new Error(`Unknown token category '${category}' on '${label}'`);
  }
}

export function resolveTokens(rawSource) {
  const doc = typeof rawSource === 'string' ? JSON.parse(rawSource) : rawSource;
  if (!doc || typeof doc !== 'object' || doc.prefix !== 'ravz') {
    throw new Error('Token source must be an object with prefix "ravz"');
  }
  if (!Array.isArray(doc.modes) || doc.modes.length === 0) {
    throw new Error('Token source must declare non-empty modes[]');
  }

  for (const [cat, entries] of Object.entries(doc.primitives || {})) {
    for (const [k, v] of Object.entries(entries || {})) {
      validateValue(cat, v, `primitives.${cat}.${k}`);
    }
  }

  function resolveRef(val, mode, trail) {
    if (typeof val === 'string' && val.startsWith('{') && val.endsWith('}')) {
      const refPath = val.slice(1, -1);
      if (trail.includes(refPath)) {
        throw new Error(`Circular token alias detected: ${[...trail, refPath].join(' -> ')}`);
      }
      const target = lookupPath(doc, refPath);
      if (target === undefined) {
        throw new Error(`Missing token alias target '${refPath}'`);
      }
      if (target && typeof target === 'object' && 'modes' in target) {
        const modeVal = target.modes[mode];
        if (modeVal === undefined) {
          throw new Error(`Missing mode '${mode}' on aliased token '${refPath}'`);
        }
        return resolveRef(modeVal, mode, [...trail, refPath]);
      }
      if (target && typeof target === 'object' && 'value' in target) {
        return resolveRef(target.value, mode, [...trail, refPath]);
      }
      return resolveRef(target, mode, [...trail, refPath]);
    }
    return val;
  }

  const resolvedByMode = {};
  for (const mode of doc.modes) {
    resolvedByMode[mode] = {};
  }

  const semanticKeys = Object.keys(doc.semantics || {}).sort();
  const semanticMeta = {};
  for (const key of semanticKeys) {
    const spec = doc.semantics[key];
    if (!spec || typeof spec !== 'object' || typeof spec.category !== 'string') {
      throw new Error(`Semantic token '${key}' missing category`);
    }
    if (typeof spec.description !== 'string' || spec.description.trim().length === 0) {
      throw new Error(`Semantic token '${key}' missing non-empty description`);
    }
    semanticMeta[key] = { category: spec.category, description: spec.description };
    for (const mode of doc.modes) {
      const rawVal = spec.modes ? spec.modes[mode] : spec.value;
      if (rawVal === undefined) {
        throw new Error(`Semantic token '${key}' missing value for mode '${mode}'`);
      }
      const resolved = resolveRef(rawVal, mode, [`semantics.${key}`]);
      validateValue(spec.category, resolved, `semantics.${key}[${mode}]`);
      resolvedByMode[mode][key] = { category: spec.category, value: resolved };
    }
  }

  const componentKeys = Object.keys(doc.components || {}).sort();
  const resolvedComponentsByMode = {};
  const componentMeta = {};
  for (const mode of doc.modes) {
    resolvedComponentsByMode[mode] = {};
  }
  for (const key of componentKeys) {
    const spec = doc.components[key];
    if (!spec || typeof spec !== 'object' || typeof spec.category !== 'string') {
      throw new Error(`Component token '${key}' missing category`);
    }
    if (typeof spec.description !== 'string' || spec.description.trim().length === 0) {
      throw new Error(`Component token '${key}' missing non-empty description`);
    }
    componentMeta[key] = {
      category: spec.category,
      description: spec.description,
      rawAlias: typeof spec.value === 'string' ? spec.value : null,
    };
    for (const mode of doc.modes) {
      const rawVal = spec.modes ? spec.modes[mode] : spec.value;
      if (rawVal === undefined) {
        throw new Error(`Component token '${key}' missing value for mode '${mode}'`);
      }
      const resolved = resolveRef(rawVal, mode, [`components.${key}`]);
      validateValue(spec.category, resolved, `components.${key}[${mode}]`);
      resolvedComponentsByMode[mode][key] = { category: spec.category, value: resolved };
    }
  }

  const forcedColors = {};
  for (const [k, sysColor] of Object.entries(doc.forcedColors || {})) {
    if (!(k in (doc.semantics || {}))) {
      throw new Error(`forcedColors references unknown semantic token '${k}'`);
    }
    if (!SYSTEM_COLORS.has(sysColor)) {
      throw new Error(`forcedColors['${k}'] uses unsupported CSS system color '${sysColor}'`);
    }
    forcedColors[k] = sysColor;
  }

  const pairings = Array.isArray(doc.pairings) ? doc.pairings : [];
  for (const p of pairings) {
    if (!p.id || !(p.foreground in (doc.semantics || {})) || !(p.background in (doc.semantics || {}))) {
      throw new Error(`Invalid contrast pairing '${p?.id}': foreground/background must be semantic tokens`);
    }
    if (p.compositeOver && !(p.compositeOver in (doc.semantics || {}))) {
      throw new Error(`Invalid contrast pairing '${p.id}': compositeOver '${p.compositeOver}' is not a semantic token`);
    }
  }

  return {
    prefix: doc.prefix,
    modes: doc.modes,
    resolvedByMode,
    resolvedComponentsByMode,
    semanticMeta,
    componentMeta,
    forcedColors,
    pairings,
  };
}

function cssVal(entry) {
  if (typeof entry.value === 'number') {
    if (entry.category === 'layer') return String(entry.value);
    if (entry.category === 'motion') return `${entry.value}ms`;
    return `${entry.value}px`;
  }
  return String(entry.value);
}

function componentCssExpression(prefix, meta, entry) {
  if (meta.rawAlias && meta.rawAlias.startsWith('{semantics.') && meta.rawAlias.endsWith('}')) {
    const semKey = meta.rawAlias.slice('{semantics.'.length, -1);
    return `var(--${prefix}-${toKebab(semKey)})`;
  }
  return cssVal(entry);
}

function colorSchemeForMode(mode) {
  return mode === 'dark' || mode === 'high-contrast' || mode === 'elegant-dark' ? 'dark' : 'light';
}

function renderModeDeclarations(prefix, modeEntries, compEntries, componentMeta, mode, includeComponents) {
  let block = `  color-scheme: ${colorSchemeForMode(mode)};\n`;
  for (const [key, entry] of Object.entries(modeEntries)) {
    block += `  --${prefix}-${toKebab(key)}: ${cssVal(entry)};\n`;
  }
  if (includeComponents) {
    for (const [key, entry] of Object.entries(compEntries)) {
      block += `  --${prefix}-${toKebab(key)}: ${componentCssExpression(prefix, componentMeta[key], entry)};\n`;
    }
  }
  return block;
}

export function renderArtifacts(rawText) {
  const inputHash = crypto.createHash('sha256').update(rawText, 'utf8').digest('hex').slice(0, 16);
  const {
    prefix,
    modes,
    resolvedByMode,
    resolvedComponentsByMode,
    semanticMeta,
    componentMeta,
    forcedColors,
    pairings,
  } = resolveTokens(rawText);

  const headerComment = (commentPrefix) =>
    `${commentPrefix} @generated by ${GENERATOR_ID}\n${commentPrefix} input-sha256: ${inputHash}\n${commentPrefix} DO NOT EDIT BY HAND.\n\n`;

  // 1. Scoped CSS (NO :root rules — scoped strictly to [data-ravz-root] and [data-ravz-portal], §6.6 & §7.3)
  let css = `/* @generated by ${GENERATOR_ID} | input-sha256: ${inputHash} | DO NOT EDIT BY HAND. */\n\n`;

  // Default light mode on root and portals (plus explicit data-ravz-theme="light" and system default)
  css += `[data-ravz-root],\n[data-ravz-portal],\n[data-ravz-root][data-ravz-theme="light"],\n[data-ravz-portal][data-ravz-theme="light"],\n[data-ravz-root][data-ravz-theme="system"],\n[data-ravz-portal][data-ravz-theme="system"] {\n`;
  css += renderModeDeclarations(
    prefix,
    resolvedByMode.light,
    resolvedComponentsByMode.light,
    componentMeta,
    'light',
    true,
  );
  css += `}\n\n`;

  for (const mode of modes) {
    if (mode === 'light') continue;
    css += `[data-ravz-root][data-ravz-theme="${mode}"],\n[data-ravz-portal][data-ravz-theme="${mode}"] {\n`;
    css += renderModeDeclarations(
      prefix,
      resolvedByMode[mode],
      resolvedComponentsByMode[mode],
      componentMeta,
      mode,
      false,
    );
    css += `}\n\n`;
  }

  // System theme automatic dark & high-contrast preference media queries (SSR flash-free, §6.4)
  if (resolvedByMode.elegant && resolvedByMode['elegant-dark']) {
    css += `[data-ravz-root][data-ravz-theme="elegant-system"],\n[data-ravz-portal][data-ravz-theme="elegant-system"] {\n`;
    css += renderModeDeclarations(
      prefix,
      resolvedByMode.elegant,
      resolvedComponentsByMode.elegant,
      componentMeta,
      'elegant',
      false,
    );
    css += `}\n\n`;
    css += `@media (prefers-color-scheme: dark) {\n`;
    css += `  [data-ravz-root][data-ravz-theme="elegant-system"],\n  [data-ravz-portal][data-ravz-theme="elegant-system"] {\n`;
    css += renderModeDeclarations(
      prefix,
      resolvedByMode['elegant-dark'],
      resolvedComponentsByMode['elegant-dark'],
      componentMeta,
      'elegant-dark',
      false,
    )
      .split('\n')
      .map((line) => (line ? `  ${line}` : ''))
      .join('\n');
    css += `  }\n}\n\n`;
  }

  if (resolvedByMode.dark) {
    css += `@media (prefers-color-scheme: dark) {\n`;
    css += `  [data-ravz-root][data-ravz-theme="system"],\n  [data-ravz-portal][data-ravz-theme="system"] {\n`;
    css += renderModeDeclarations(
      prefix,
      resolvedByMode.dark,
      resolvedComponentsByMode.dark,
      componentMeta,
      'dark',
      false,
    )
      .split('\n')
      .map((line) => (line ? `  ${line}` : ''))
      .join('\n');
    css += `  }\n}\n\n`;
  }

  if (resolvedByMode['high-contrast-light'] && resolvedByMode['high-contrast']) {
    css += `@media (prefers-contrast: more) {\n`;
    css += `  [data-ravz-root][data-ravz-theme="system"],\n  [data-ravz-portal][data-ravz-theme="system"],\n  [data-ravz-root][data-ravz-theme="elegant-system"],\n  [data-ravz-portal][data-ravz-theme="elegant-system"] {\n`;
    css += renderModeDeclarations(
      prefix,
      resolvedByMode['high-contrast-light'],
      resolvedComponentsByMode['high-contrast-light'],
      componentMeta,
      'high-contrast-light',
      false,
    )
      .split('\n')
      .map((line) => (line ? `  ${line}` : ''))
      .join('\n');
    css += `  }\n}\n\n`;
    css += `@media (prefers-color-scheme: dark) and (prefers-contrast: more) {\n`;
    css += `  [data-ravz-root][data-ravz-theme="system"],\n  [data-ravz-portal][data-ravz-theme="system"],\n  [data-ravz-root][data-ravz-theme="elegant-system"],\n  [data-ravz-portal][data-ravz-theme="elegant-system"] {\n`;
    css += renderModeDeclarations(
      prefix,
      resolvedByMode['high-contrast'],
      resolvedComponentsByMode['high-contrast'],
      componentMeta,
      'high-contrast',
      false,
    )
      .split('\n')
      .map((line) => (line ? `  ${line}` : ''))
      .join('\n');
    css += `  }\n}\n\n`;
  }

  // Forced-colors mapping (§6.3)
  if (Object.keys(forcedColors).length > 0) {
    css += `@media (forced-colors: active) {\n`;
    css += `  [data-ravz-root],\n  [data-ravz-portal] {\n`;
    for (const key of Object.keys(forcedColors).sort()) {
      css += `    --${prefix}-${toKebab(key)}: ${forcedColors[key]};\n`;
    }
    css += `    --${prefix}-border-width-control: 2px;\n`;
    css += `    --${prefix}-toolbar-shadow: none;\n`;
    css += `    --${prefix}-popover-shadow: none;\n`;
    css += `    --${prefix}-dialog-shadow: none;\n`;
    css += `  }\n}\n\n`;
  }

  // Reduced-motion collapse (§6.2 & §7.7)
  css += `@media (prefers-reduced-motion: reduce) {\n`;
  css += `  [data-ravz-root],\n  [data-ravz-portal] {\n`;
  for (const [key, meta] of Object.entries(semanticMeta)) {
    if (meta.category === 'motion' && typeof resolvedByMode.light[key].value === 'number') {
      css += `    --${prefix}-${toKebab(key)}: 0ms;\n`;
    }
  }
  css += `  }\n}\n`;

  // 2. TypeScript (@ravz/tokens generated module + tools/tokens-gen/generated/tokens.ts)
  const tsPayload = {};
  for (const mode of modes) {
    tsPayload[mode] = {};
    for (const [key, entry] of Object.entries(resolvedByMode[mode])) {
      tsPayload[mode][key] = entry.value;
    }
  }
  const compPayload = {};
  for (const mode of modes) {
    compPayload[mode] = {};
    for (const [key, entry] of Object.entries(resolvedComponentsByMode[mode])) {
      compPayload[mode][key] = entry.value;
    }
  }
  const cssVarsMap = {};
  const tokenCategoriesMap = {};
  for (const [key, meta] of Object.entries(semanticMeta)) {
    cssVarsMap[key] = `--${prefix}-${toKebab(key)}`;
    tokenCategoriesMap[key] = meta.category;
  }
  for (const [key, meta] of Object.entries(componentMeta)) {
    cssVarsMap[key] = `--${prefix}-${toKebab(key)}`;
    tokenCategoriesMap[key] = meta.category;
  }

  const ts =
    headerComment('//') +
    `/** @public */\nexport const TOKEN_MODES = ${JSON.stringify(modes)} as const;\n\n` +
    `/** @public */\nexport type RavzTokenMode = (typeof TOKEN_MODES)[number];\n\n` +
    `/** @public */\nexport type BuiltinThemeName = RavzTokenMode | 'system' | 'elegant-system';\n\n` +
    `/** @public */\nexport const RAVZ_TOKENS = ${JSON.stringify(tsPayload, null, 2)} as const;\n\n` +
    `/** @public */\nexport const RAVZ_COMPONENT_TOKENS = ${JSON.stringify(compPayload, null, 2)} as const;\n\n` +
    `/** @public */\nexport const RAVZ_TOKEN_CSS_VARS = ${JSON.stringify(cssVarsMap, null, 2)} as const;\n\n` +
    `/** @public */\nexport const RAVZ_TOKEN_CATEGORIES = ${JSON.stringify(tokenCategoriesMap, null, 2)} as const;\n\n` +
    `/** @public */\nexport const RAVZ_FORCED_COLORS = ${JSON.stringify(forcedColors, null, 2)} as const;\n\n` +
    `/** @public */\nexport interface ContrastPairingSpec {\n` +
    `  readonly id: string;\n` +
    `  readonly description: string;\n` +
    `  readonly role: 'normal-text' | 'large-text' | 'ui-boundary' | 'focus-indicator' | 'disabled';\n` +
    `  readonly foreground: SemanticTokenName;\n` +
    `  readonly background: SemanticTokenName;\n` +
    `  readonly compositeOver?: SemanticTokenName;\n` +
    `  readonly minRatio: number;\n` +
    `  readonly highContrastMinRatio: number;\n` +
    `  readonly exempt?: boolean;\n` +
    `}\n\n` +
    `/** @public */\nexport type SemanticTokenName = keyof (typeof RAVZ_TOKENS)['light'];\n\n` +
    `/** @public */\nexport type ComponentTokenName = keyof (typeof RAVZ_COMPONENT_TOKENS)['light'];\n\n` +
    `/** @public */\nexport type TokenName = SemanticTokenName | ComponentTokenName;\n\n` +
    `/** @public */\nexport type TokenCssVar = (typeof RAVZ_TOKEN_CSS_VARS)[TokenName];\n\n` +
    `/** @public */\nexport type ThemeTokens = {\n` +
    `  readonly [K in TokenName]: string | number;\n` +
    `};\n\n` +
    `/** @public */\nexport type PartialThemeTokens = {\n` +
    `  readonly [K in TokenName]?: string | number;\n` +
    `};\n\n` +
    `/** @public */\nexport const RAVZ_CONTRAST_PAIRINGS: readonly ContrastPairingSpec[] = ${JSON.stringify(pairings, null, 2)};\n`;

  // 3. Swift (no UIKit/SwiftUI imports — pure raw constants)
  let swift = headerComment('//') + 'public enum RavzTokens {\n';
  for (const mode of modes) {
    const enumName = mode
      .split('-')
      .map((s) => s[0].toUpperCase() + s.slice(1))
      .join('');
    swift += `    public enum ${enumName} {\n`;
    for (const [key, entry] of Object.entries(resolvedByMode[mode])) {
      if (typeof entry.value === 'number') {
        swift += `        public static let ${key}: Double = ${entry.value}.0\n`;
      } else {
        swift += `        public static let ${key}: String = ${JSON.stringify(entry.value)}\n`;
      }
    }
    swift += '    }\n';
  }
  swift += '}\n';

  // 4. Kotlin (no Android/Compose imports — pure raw constants)
  let kotlin = headerComment('//') + 'package dev.ravz.tokens\n\nobject RavzTokens {\n';
  for (const mode of modes) {
    const objName = mode
      .split('-')
      .map((s) => s[0].toUpperCase() + s.slice(1))
      .join('');
    kotlin += `    object ${objName} {\n`;
    for (const [key, entry] of Object.entries(resolvedByMode[mode])) {
      const constName = toUpperSnake(key);
      if (typeof entry.value === 'number') {
        kotlin += `        const val ${constName}: Double = ${entry.value}.0\n`;
      } else {
        kotlin += `        const val ${constName}: String = ${JSON.stringify(entry.value)}\n`;
      }
    }
    kotlin += '    }\n';
  }
  kotlin += '}\n';

  // 5. Dart (no Flutter imports — pure raw constants)
  let dart = headerComment('//') + 'abstract final class RavzTokens {\n';
  for (const mode of modes) {
    const modePrefix = mode
      .split('-')
      .map((s, idx) => (idx === 0 ? s : s[0].toUpperCase() + s.slice(1)))
      .join('');
    for (const [key, entry] of Object.entries(resolvedByMode[mode])) {
      const field = `${modePrefix}${key[0].toUpperCase()}${key.slice(1)}`;
      if (typeof entry.value === 'number') {
        dart += `  static const double ${field} = ${entry.value}.0;\n`;
      } else {
        dart += `  static const String ${field} = '${String(entry.value).replace(/'/g, "\\'")}';\n`;
      }
    }
  }
  dart += '}\n';

  // 6. Rust (pure integer Q26.6 fixed-point 1/64 px and &'static str — zero floats)
  let rust =
    headerComment('//') +
    '/// Generated seed design token entry from `contracts/tokens/tokens.json` (`ADR R08` / `ADR K01`).\n' +
    '#[derive(Clone, Copy, PartialEq, Eq, Debug)]\n' +
    'pub enum RawTokenValue {\n' +
    '    /// Exact Q26.6 fixed-point length (`px * 64`, zero floating-point representation).\n' +
    '    FixedPx64(i32),\n' +
    '    /// Canonical text value (hex/rgba color, font stack, or shadow token).\n' +
    "    Text(&'static str),\n" +
    '}\n\n' +
    '/// Single resolved semantic token entry for a `(mode, semantic_key)` pair.\n' +
    '#[derive(Clone, Copy, PartialEq, Eq, Debug)]\n' +
    'pub struct GeneratedTokenEntry {\n' +
    "    pub mode: &'static str,\n" +
    "    pub key: &'static str,\n" +
    "    pub category: &'static str,\n" +
    '    pub value: RawTokenValue,\n' +
    '}\n\n' +
    'pub const TOKEN_CONTRACT_VERSION: u32 = 1;\n\n' +
    `pub const SUPPORTED_TOKEN_MODES: &[&str] = &[\n${modes.map((m) => `    ${JSON.stringify(m)},`).join('\n')}\n];\n\n`;

  const rustRows = [];
  for (const mode of modes) {
    for (const [key, entry] of Object.entries(resolvedByMode[mode])) {
      const valExpr =
        typeof entry.value === 'number'
          ? `RawTokenValue::FixedPx64(${Math.round(entry.value * 64)})`
          : `RawTokenValue::Text(${JSON.stringify(entry.value)})`;
      rustRows.push(
        `    GeneratedTokenEntry { mode: ${JSON.stringify(mode)}, key: ${JSON.stringify(key)}, category: ${JSON.stringify(entry.category)}, value: ${valExpr} },`,
      );
    }
  }
  rust += `#[rustfmt::skip]\npub const GENERATED_TOKENS: &[GeneratedTokenEntry] = &[\n${rustRows.join('\n')}\n];\n`;

  return {
    'tokens.css': css,
    'tokens.ts': ts,
    'RavzTokens.swift': swift,
    'RavzTokens.kt': kotlin,
    'ravz_tokens.dart': dart,
    'ravz_tokens.rs': rust,
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const checkOnly = process.argv.includes('--check');
  const raw = fs.readFileSync(DEFAULT_INPUT, 'utf8');
  const outputs = renderArtifacts(raw);
  fs.mkdirSync(DEFAULT_OUT_DIR, { recursive: true });
  fs.mkdirSync(PKG_TOKENS_SRC_DIR, { recursive: true });

  const pkgFiles = {
    [path.join(PKG_TOKENS_SRC_DIR, 'generated.ts')]: outputs['tokens.ts'],
    [path.join(PKG_TOKENS_SRC_DIR, 'tokens.css')]: outputs['tokens.css'],
  };

  if (checkOnly) {
    const drifted = [];
    for (const [file, expected] of Object.entries(outputs)) {
      const target = path.join(DEFAULT_OUT_DIR, file);
      if (!fs.existsSync(target) || fs.readFileSync(target, 'utf8') !== expected) {
        drifted.push(file);
      }
    }
    for (const [absTarget, expected] of Object.entries(pkgFiles)) {
      if (!fs.existsSync(absTarget) || fs.readFileSync(absTarget, 'utf8') !== expected) {
        drifted.push(path.relative(ROOT, absTarget));
      }
    }
    if (fs.existsSync(path.dirname(RUST_RENDER_TOKENS_PATH))) {
      if (
        !fs.existsSync(RUST_RENDER_TOKENS_PATH) ||
        fs.readFileSync(RUST_RENDER_TOKENS_PATH, 'utf8') !== outputs['ravz_tokens.rs']
      ) {
        drifted.push('crates/ravz-render/src/style/tokens_generated.rs');
      }
    }
    if (drifted.length > 0) {
      console.error(`[tokens-gen] DRIFT DETECTED in: ${drifted.join(', ')}. Run node tools/tokens-gen/generate.mjs`);
      process.exit(1);
    }
    console.log(`[tokens-gen] OK — generated targets + @ravz/tokens match contracts/tokens/tokens.json with 0 drift.`);
  } else {
    for (const [file, content] of Object.entries(outputs)) {
      fs.writeFileSync(path.join(DEFAULT_OUT_DIR, file), content, 'utf8');
    }
    for (const [absTarget, content] of Object.entries(pkgFiles)) {
      fs.writeFileSync(absTarget, content, 'utf8');
    }
    if (fs.existsSync(path.dirname(RUST_RENDER_TOKENS_PATH))) {
      fs.writeFileSync(RUST_RENDER_TOKENS_PATH, outputs['ravz_tokens.rs'], 'utf8');
    }
    console.log(`[tokens-gen] Generated targets under tools/tokens-gen/generated/, packages/tokens/src/, and ravz-render.`);
  }
}
