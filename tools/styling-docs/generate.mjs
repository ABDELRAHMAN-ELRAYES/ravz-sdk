import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { resolveTokens, toKebab } from '../tokens-gen/generate.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const TOKENS_JSON_PATH = path.join(ROOT, 'contracts/tokens/tokens.json');
const TOKENS_CSS_PATH = path.join(ROOT, 'packages/tokens/src/tokens.css');
const KIT_LAYERS_CSS_PATH = path.join(ROOT, 'packages/react-kit/src/styles/kit-layers.css');
const KIT_PARTS_CSS_DIR = path.join(ROOT, 'packages/react-kit/src/styles/parts');
const PARTS_TS_PATH = path.join(ROOT, 'packages/react-kit/src/styles/parts.ts');
const OUT_RAVZ_CSS_PATH = path.join(ROOT, 'packages/react-kit/src/styles/ravz.css');
const OUT_SNAPSHOT_PATH = path.join(ROOT, 'contracts/api/styling-contract.snapshot.json');
const OUT_GUIDE_PATH = path.join(ROOT, 'docs/guides/styling-contract.md');
const GENERATOR_ID = 'tools/styling-docs/generate.mjs@1.0.0';

function extractFrozenStringArray(tsSource, constName) {
  const re = new RegExp(`export const ${constName}\\s*=\\s*Object\\.freeze\\(\\[([\\s\\S]*?)\\]\\s*as const\\)`, 'm');
  const m = re.exec(tsSource);
  if (!m) {
    throw new Error(`[styling-docs] Could not extract ${constName} from parts.ts`);
  }
  const items = [];
  const itemRe = /'([^']+)'/g;
  let im;
  while ((im = itemRe.exec(m[1])) !== null) {
    items.push(im[1]);
  }
  return items;
}

/**
 * Enforces §6.8 and §7.2–§7.5 CSS architectural rules on `kit-layers.css`.
 */
export function lintKitStylesheet(kitCss, definedCssVars) {
  const errors = [];

  if (/\:root\b/.test(kitCss)) {
    errors.push('Forbidden :root selector found in kit-layers.css (must scope to [data-ravz-root] / [data-ravz-portal])');
  }
  if (/!important\b/i.test(kitCss)) {
    errors.push('Forbidden !important found in kit-layers.css');
  }

  const lines = kitCss.split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    const lineNo = i + 1;
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith('/*') || trimmed.startsWith('*') || trimmed.startsWith('@')) {
      continue;
    }

    // Ban ID selectors
    if (!trimmed.includes(':') && /#[A-Za-z_-]/.test(trimmed)) {
      errors.push(`Line ${lineNo}: Forbidden ID selector in '${trimmed}'`);
    }

    // Check declaration lines (contain ':' and ';')
    if (trimmed.includes(':') && trimmed.endsWith(';')) {
      const colonIdx = trimmed.indexOf(':');
      const prop = trimmed.slice(0, colonIdx).trim();
      const val = trimmed.slice(colonIdx + 1, -1).trim();

      // Ban physical left/right layout properties (§7.5)
      if (/^(margin|padding|border)-(left|right)\b/.test(prop) || prop === 'left' || prop === 'right') {
        errors.push(`Line ${lineNo}: Physical property '${prop}' forbidden; use CSS logical properties`);
      }
      if (prop === 'text-align' && /^(left|right)$/.test(val)) {
        errors.push(`Line ${lineNo}: Physical text-align '${val}' forbidden; use start/end`);
      }

      // Ban literal colors (#hex, rgb, rgba, hsl)
      if (/#[0-9A-Fa-f]{3,8}\b|\brgba?\(|\bhsla?\(/i.test(val)) {
        errors.push(`Line ${lineNo}: Hardcoded color literal in '${trimmed}'; reference a --ravz-* token`);
      }

      // Ban literal pixel lengths outside tokens
      if (/\b\d+(?:\.\d+)?px\b/.test(val)) {
        errors.push(`Line ${lineNo}: Hardcoded pixel length in '${trimmed}'; reference a --ravz-* token`);
      }
    }
  }

  // Verify every var(--ravz-*) referenced is defined in contracts/tokens/tokens.json
  const usedVars = new Set();
  const varRe = /var\((--ravz-[a-z0-9-]+)\)/g;
  let vm;
  while ((vm = varRe.exec(kitCss)) !== null) {
    const v = vm[1];
    usedVars.add(v);
    if (!definedCssVars.has(v)) {
      errors.push(`Undefined CSS custom property referenced: ${v}`);
    }
  }

  return { errors, usedVars };
}

export function buildStylingArtifacts() {
  const tokensRaw = fs.readFileSync(TOKENS_JSON_PATH, 'utf8');
  const tokensCss = fs.readFileSync(TOKENS_CSS_PATH, 'utf8');
  let kitCss = fs.readFileSync(KIT_LAYERS_CSS_PATH, 'utf8');
  if (fs.existsSync(KIT_PARTS_CSS_DIR)) {
    const partFiles = fs
      .readdirSync(KIT_PARTS_CSS_DIR)
      .filter((f) => f.endsWith('.css'))
      .sort();
    for (const file of partFiles) {
      kitCss += `\n\n/* --- parts/${file} --- */\n` + fs.readFileSync(path.join(KIT_PARTS_CSS_DIR, file), 'utf8');
    }
  }
  const partsTs = fs.readFileSync(PARTS_TS_PATH, 'utf8');

  const resolved = resolveTokens(tokensRaw);
  const definedCssVars = new Set();
  const tokenRows = [];

  for (const [key, meta] of Object.entries(resolved.semanticMeta)) {
    const cssVar = `--ravz-${toKebab(key)}`;
    definedCssVars.add(cssVar);
    tokenRows.push({
      cssVar,
      layer: 'semantic',
      category: meta.category,
      description: meta.description,
    });
  }
  for (const [key, meta] of Object.entries(resolved.componentMeta)) {
    const cssVar = `--ravz-${toKebab(key)}`;
    definedCssVars.add(cssVar);
    tokenRows.push({
      cssVar,
      layer: 'component',
      category: meta.category,
      description: meta.description,
    });
  }
  tokenRows.sort((a, b) => a.cssVar.localeCompare(b.cssVar));

  const { errors, usedVars } = lintKitStylesheet(kitCss, definedCssVars);
  if (errors.length > 0) {
    throw new Error(`[styling-docs] CSS policy lint failed:\n  - ${errors.join('\n  - ')}`);
  }

  const unusedTokens = [...definedCssVars].filter((v) => !usedVars.has(v)).sort();
  const parts = extractFrozenStringArray(partsTs, 'RAVZ_PART_NAMES');
  const stateAttributes = extractFrozenStringArray(partsTs, 'RAVZ_STATE_ATTRIBUTES');

  const inputHash = crypto
    .createHash('sha256')
    .update(tokensCss)
    .update(kitCss)
    .update(partsTs)
    .digest('hex')
    .slice(0, 16);

  const indentedTokensCss = tokensCss
    .trim()
    .split('\n')
    .map((line) => (line.length > 0 ? `  ${line}` : ''))
    .join('\n');

  const ravzCss =
    `/* @generated by ${GENERATOR_ID} | input-sha256: ${inputHash} | DO NOT EDIT BY HAND. */\n` +
    `@layer ravz.tokens, ravz.base, ravz.content, ravz.chrome;\n\n` +
    `@layer ravz.tokens {\n${indentedTokensCss}\n}\n\n` +
    `${kitCss.trim()}\n`;

  const snapshotObj = {
    generator: GENERATOR_ID,
    contractVersion: 1,
    layers: ['ravz.tokens', 'ravz.base', 'ravz.content', 'ravz.chrome'],
    parts,
    stateAttributes,
    customProperties: tokenRows.map((t) => t.cssVar),
    usedCustomPropertyCount: usedVars.size,
    unusedCustomProperties: unusedTokens,
  };
  const snapshotJson = `${JSON.stringify(snapshotObj, null, 2)}\n`;

  const guideMd =
    `# Styling Contract Reference (` + '`@ravz/react-kit`' + `)\n\n` +
    `**Purpose:** Authoritative, generated reference of Ravz SDK's public styling contract — cascade layers, named parts (` + '`data-ravz-part`' + `), state attributes, and CSS custom properties (` + '`--ravz-*`' + `).\n\n` +
    `> Generated by \`${GENERATOR_ID}\`. Do not edit manually; run \`node tools/styling-docs/generate.mjs\`.\n\n` +
    `## Stability Policy\n\n` +
    `- **Promised public contract:** \`@layer\` order, \`data-ravz-part\` names, documented \`data-*\` state attributes, \`classNames\` keys, and \`--ravz-*\` custom properties.\n` +
    `- **Not promised:** Internal class names or DOM nesting beyond documented parts.\n` +
    `- **Breaking-change rule:** Renaming or removing any documented token, part, or state attribute is a breaking change; adding new ones is non-breaking.\n\n` +
    `## Cascade Layers & Override Strategies\n\n` +
    `\`@ravz/react-kit/styles.css\` declares:\n\n` +
    '```css\n@layer ravz.tokens, ravz.base, ravz.content, ravz.chrome;\n```\n\n' +
    `1. **Unlayered consumer CSS (simplest):** Any unlayered CSS rule beats layered Ravz rules automatically with zero \`!important\`.\n` +
    `2. **Layered consumer CSS / Tailwind v4:** Declare your layer after \`ravz.chrome\` or pass utility classes via \`classNames={{ toolbar: '...', content: '...' }}\`.\n` +
    `3. **No kit stylesheet:** Skip importing \`@ravz/react-kit/styles.css\` to render unstyled accessible markup.\n\n` +
    `## Named Parts (\`data-ravz-part\`)\n\n` +
    parts.map((p) => `- \`${p}\``).join('\n') +
    `\n\n## State & Scope Attributes\n\n` +
    stateAttributes.map((a) => `- \`${a}\``).join('\n') +
    `\n\n## CSS Custom Properties (\`--ravz-*\`, ${tokenRows.length} total)\n\n` +
    `| Custom Property | Layer | Category | Description |\n` +
    `| --- | --- | --- | --- |\n` +
    tokenRows.map((t) => `| \`${t.cssVar}\` | ${t.layer} | ${t.category} | ${t.description} |`).join('\n') +
    `\n`;

  return { ravzCss, snapshotJson, guideMd, stats: { parts: parts.length, tokens: tokenRows.length, used: usedVars.size, unused: unusedTokens.length } };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const checkOnly = process.argv.includes('--check');
  const { ravzCss, snapshotJson, guideMd, stats } = buildStylingArtifacts();
  const targets = [
    [OUT_RAVZ_CSS_PATH, ravzCss],
    [OUT_SNAPSHOT_PATH, snapshotJson],
    [OUT_GUIDE_PATH, guideMd],
  ];

  if (checkOnly) {
    const drifted = [];
    for (const [absPath, expected] of targets) {
      if (!fs.existsSync(absPath) || fs.readFileSync(absPath, 'utf8') !== expected) {
        drifted.push(path.relative(ROOT, absPath));
      }
    }
    if (drifted.length > 0) {
      console.error(`[styling-docs] DRIFT DETECTED in: ${drifted.join(', ')}. Run node tools/styling-docs/generate.mjs`);
      process.exit(1);
    }
    console.log(
      `[styling-docs] OK — ravz.css lint clean, ${stats.parts} parts, ${stats.tokens} tokens (${stats.used} referenced in kit-layers.css, ${stats.unused} extra/override hooks), 0 drift.`,
    );
  } else {
    for (const [absPath, content] of targets) {
      fs.mkdirSync(path.dirname(absPath), { recursive: true });
      fs.writeFileSync(absPath, content, 'utf8');
    }
    console.log(
      `[styling-docs] Generated ravz.css (${Buffer.byteLength(ravzCss, 'utf8')} bytes), styling-contract.snapshot.json, and docs/guides/styling-contract.md (${stats.parts} parts, ${stats.tokens} tokens).`,
    );
  }
}
