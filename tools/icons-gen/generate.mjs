import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const MANIFEST_PATH = path.join(ROOT, 'contracts/icons/manifest.json');
const SVG_DIR = path.join(ROOT, 'packages/icons/svg');
const SRC_DIR = path.join(ROOT, 'packages/icons/src');
const ICONS_OUT_DIR = path.join(SRC_DIR, 'icons');
const GEOMETRY_OUT_PATH = path.join(ROOT, 'packages/icons/geometry/icons-geometry.json');
const GENERATOR_ID = 'tools/icons-gen/generate.mjs@1.0.0';

const ALLOWED_TAGS = new Set(['path', 'line', 'polyline', 'polygon', 'rect', 'circle', 'ellipse']);
const ALLOWED_ATTRS = new Set([
  'd',
  'x',
  'y',
  'width',
  'height',
  'rx',
  'ry',
  'cx',
  'cy',
  'r',
  'x1',
  'y1',
  'x2',
  'y2',
  'points',
]);

const FORBIDDEN_PATTERNS = [
  { re: /<script\b/i, reason: 'forbidden <script> element' },
  { re: /<style\b/i, reason: 'forbidden <style> element' },
  { re: /<foreignObject\b/i, reason: 'forbidden <foreignObject> element' },
  { re: /<text\b/i, reason: 'forbidden <text> element' },
  { re: /<image\b/i, reason: 'forbidden <image> element' },
  { re: /<use\b/i, reason: 'forbidden <use> element' },
  { re: /\bon[a-z]+\s*=/i, reason: 'forbidden event-handler attribute' },
  { re: /\b(?:xlink:)?href\s*=/i, reason: 'forbidden external/href reference' },
  { re: /\bstyle\s*=/i, reason: 'forbidden inline style attribute' },
  { re: /javascript:|data:|https?:\/\//i, reason: 'forbidden URI scheme inside SVG geometry' },
];

export function toPascalIconName(kebab) {
  return (
    kebab
      .split('-')
      .map((s) => s.charAt(0).toUpperCase() + s.slice(1))
      .join('') + 'Icon'
  );
}

/**
 * Validates and parses a source SVG into neutral geometry elements (`§8.1`, `§8.2`).
 * Throws on any hostile element, attribute, URL, or hardcoded color.
 */
export function validateAndParseSvg(svgText, iconName) {
  if (typeof svgText !== 'string' || svgText.trim().length === 0) {
    throw new Error(`[icons-gen] SVG '${iconName}' is empty`);
  }

  // Strip XML comments before inspection (but check raw text for script/foreignObject first)
  for (const rule of FORBIDDEN_PATTERNS) {
    // Allow xmlns="http://www.w3.org/2000/svg" on root <svg> only
    const scrubbed = svgText.replace(/xmlns="http:\/\/www\.w3\.org\/2000\/svg"/g, '');
    if (rule.re.test(scrubbed)) {
      throw new Error(`[icons-gen] Security violation in '${iconName}': ${rule.reason}`);
    }
  }

  const svgOpenMatch = /<svg\b([^>]*)>([\s\S]*?)<\/svg>/i.exec(svgText.trim());
  if (!svgOpenMatch) {
    throw new Error(`[icons-gen] '${iconName}' must contain a single root <svg>...</svg> element`);
  }
  const svgAttrs = svgOpenMatch[1];
  const inner = svgOpenMatch[2].trim();

  if (!/viewBox\s*=\s*"0 0 24 24"/.test(svgAttrs)) {
    throw new Error(`[icons-gen] '${iconName}' must declare viewBox="0 0 24 24"`);
  }
  if (/stroke\s*=\s*"(?!currentColor")[^"]+"/i.test(svgAttrs) || /fill\s*=\s*"(?!none"|currentColor")[^"]+"/i.test(svgAttrs)) {
    throw new Error(`[icons-gen] '${iconName}' must not hardcode colors (use currentColor/none only)`);
  }

  const elements = [];
  const tagRe = /<([a-zA-Z][a-zA-Z0-9]*)\b([^>]*?)\/?\s*>/g;
  let match;
  let consumed = '';
  while ((match = tagRe.exec(inner)) !== null) {
    consumed += match[0];
    const tag = match[1].toLowerCase();
    const rawAttrs = match[2];
    if (!ALLOWED_TAGS.has(tag)) {
      throw new Error(`[icons-gen] '${iconName}' uses disallowed SVG element <${tag}>`);
    }
    const attrs = {};
    const attrRe = /([a-zA-Z0-9:-]+)\s*=\s*"([^"]*)"/g;
    let aMatch;
    while ((aMatch = attrRe.exec(rawAttrs)) !== null) {
      const k = aMatch[1];
      const v = aMatch[2];
      if (!ALLOWED_ATTRS.has(k)) {
        throw new Error(`[icons-gen] '${iconName}' <${tag}> uses disallowed attribute '${k}'`);
      }
      if (k === 'd' && !/^[0-9eE.,\-\sMmLlHhVvCcSsQqTtAaZz]+$/.test(v)) {
        throw new Error(`[icons-gen] '${iconName}' <path> contains invalid path data '${v}'`);
      }
      attrs[k] = v;
    }
    elements.push({ tag, attrs });
  }

  if (elements.length === 0) {
    throw new Error(`[icons-gen] '${iconName}' contains no geometry elements`);
  }
  const leftover = inner.replace(tagRe, '').trim();
  if (leftover.length > 0) {
    throw new Error(`[icons-gen] '${iconName}' contains unexpected text/markup: ${JSON.stringify(leftover)}`);
  }

  return {
    viewBox: '0 0 24 24',
    strokeWidth: 2,
    strokeLinecap: 'round',
    strokeLinejoin: 'round',
    elements,
  };
}

function renderIconComponentTs(meta, parsed, inputHash) {
  const compName = toPascalIconName(meta.name);
  const childrenExpr = parsed.elements
    .map(
      (el, idx) =>
        `createElement('${el.tag}', { key: ${idx}, ${Object.entries(el.attrs)
          .map(([k, v]) => `${JSON.stringify(k)}: ${JSON.stringify(v)}`)
          .join(', ')} })`,
    )
    .join(',\n      ');

  return (
    `// @generated by ${GENERATOR_ID} | input-sha256: ${inputHash} | DO NOT EDIT BY HAND.\n` +
    `import { createElement, forwardRef, type ForwardedRef, type ReactElement } from 'react';\n` +
    `import type { RavzIconProps } from '../types';\n\n` +
    `/** @public */\n` +
    `export const ${compName} = /*#__PURE__*/ forwardRef<SVGSVGElement, RavzIconProps>(\n` +
    `  function ${compName}Inner(props: RavzIconProps, ref: ForwardedRef<SVGSVGElement>): ReactElement {\n` +
    `    const { size = 18, title, className, mirrorInRtl = ${meta.mirrorInRtl}, ...rest } = props;\n` +
    `    const svgProps: Record<string, unknown> = {\n` +
    `      ...rest,\n` +
    `      ref,\n` +
    `      xmlns: 'http://www.w3.org/2000/svg',\n` +
    `      width: size,\n` +
    `      height: size,\n` +
    `      viewBox: '0 0 24 24',\n` +
    `      fill: 'none',\n` +
    `      stroke: 'currentColor',\n` +
    `      strokeWidth: 2,\n` +
    `      strokeLinecap: 'round',\n` +
    `      strokeLinejoin: 'round',\n` +
    `      className,\n` +
    `      'data-ravz-icon': '${meta.name}',\n` +
    `      ...(mirrorInRtl ? { 'data-ravz-mirror-rtl': 'true' } : {}),\n` +
    `      ...(title ? { role: 'img' } : { 'aria-hidden': true }),\n` +
    `    };\n` +
    `    return createElement(\n` +
    `      'svg',\n` +
    `      svgProps,\n` +
    `      title ? createElement('title', null, title) : null,\n` +
    `      ${childrenExpr},\n` +
    `    );\n` +
    `  },\n` +
    `);\n` +
    `${compName}.displayName = '${compName}';\n`
  );
}

export function buildAllIconArtifacts(manifestText, svgMap) {
  const manifest = JSON.parse(manifestText);
  if (!manifest || !Array.isArray(manifest.icons) || manifest.icons.length === 0) {
    throw new Error('[icons-gen] manifest.json must contain a non-empty icons array');
  }

  const hash = crypto.createHash('sha256');
  hash.update(manifestText, 'utf8');

  const seenNames = new Set();
  const parsedEntries = [];

  for (const meta of manifest.icons) {
    if (!meta.name || !/^[a-z0-9-]+$/.test(meta.name)) {
      throw new Error(`[icons-gen] Invalid kebab-case icon name: ${JSON.stringify(meta.name)}`);
    }
    if (seenNames.has(meta.name)) {
      throw new Error(`[icons-gen] Duplicate icon name in manifest: '${meta.name}'`);
    }
    seenNames.add(meta.name);
    if (!meta.license || !meta.source || !meta.labelKey || !meta.url) {
      throw new Error(`[icons-gen] Manifest entry '${meta.name}' missing required provenance/license/labelKey`);
    }
    const svgText = svgMap.get(meta.name);
    if (svgText === undefined) {
      throw new Error(`[icons-gen] Missing SVG file packages/icons/svg/${meta.name}.svg`);
    }
    hash.update(meta.name, 'utf8');
    hash.update(svgText, 'utf8');
    const parsed = validateAndParseSvg(svgText, meta.name);
    parsedEntries.push({ meta, parsed });
  }

  const inputHash = hash.digest('hex').slice(0, 16);
  const files = {};

  for (const { meta, parsed } of parsedEntries) {
    files[`src/icons/${meta.name}.ts`] = renderIconComponentTs(meta, parsed, inputHash);
  }

  // Neutral geometry intermediate for native Phase 8 & 9 generators (§8.2)
  const geometryDoc = {
    generator: GENERATOR_ID,
    inputSha256: inputHash,
    contractVersion: manifest.contractVersion,
    grid: manifest.grid,
    strokeWidth: manifest.strokeWidth,
    strokeLinecap: manifest.strokeLinecap,
    strokeLinejoin: manifest.strokeLinejoin,
    icons: parsedEntries.map(({ meta, parsed }) => ({
      name: meta.name,
      category: meta.category,
      labelKey: meta.labelKey,
      mirrorInRtl: Boolean(meta.mirrorInRtl),
      decorative: Boolean(meta.decorative),
      viewBox: parsed.viewBox,
      elements: parsed.elements,
    })),
  };
  files['geometry/icons-geometry.json'] = `${JSON.stringify(geometryDoc, null, 2)}\n`;

  // Barrel index with explicit named exports & tree-shakeable metadata
  const imports = parsedEntries
    .map(({ meta }) => `import { ${toPascalIconName(meta.name)} } from './icons/${meta.name}';`)
    .join('\n');
  const reexports = parsedEntries
    .map(({ meta }) => `export { ${toPascalIconName(meta.name)} } from './icons/${meta.name}';`)
    .join('\n');
  const recordLines = parsedEntries
    .map(({ meta }) => `  '${meta.name}': ${toPascalIconName(meta.name)},`)
    .join('\n');
  const nameUnion = parsedEntries.map(({ meta }) => `'${meta.name}'`).join('\n  | ');
  const metaList = parsedEntries.map(({ meta }) => ({
    name: meta.name,
    category: meta.category,
    labelKey: meta.labelKey,
    mirrorInRtl: Boolean(meta.mirrorInRtl),
    decorative: Boolean(meta.decorative),
  }));

  files['src/index.ts'] =
    `// @generated by ${GENERATOR_ID} | input-sha256: ${inputHash} | DO NOT EDIT BY HAND.\n` +
    `import type { RavzIconComponent } from './types';\n` +
    `${imports}\n\n` +
    `export type { RavzIconComponent, RavzIconProps, SafeIconPathSpec } from './types';\n` +
    `export { validateSafeIconPathData } from './safe-path';\n\n` +
    `${reexports}\n\n` +
    `/** @public */\n` +
    `export type IconName =\n  | ${nameUnion};\n\n` +
    `/** @public */\n` +
    `export interface IconMetadata {\n` +
    `  readonly name: IconName;\n` +
    `  readonly category: string;\n` +
    `  readonly labelKey: string;\n` +
    `  readonly mirrorInRtl: boolean;\n` +
    `  readonly decorative: boolean;\n` +
    `}\n\n` +
    `/** @public */\n` +
    `export const ICON_METADATA: readonly IconMetadata[] = Object.freeze(${JSON.stringify(metaList, null, 2)});\n\n` +
    `/** @public */\n` +
    `export const ICON_METADATA_BY_NAME: Readonly<Record<IconName, IconMetadata>> = Object.freeze(\n` +
    `  ICON_METADATA.reduce((acc, item) => {\n` +
    `    acc[item.name] = item;\n` +
    `    return acc;\n` +
    `  }, {} as Record<IconName, IconMetadata>),\n` +
    `);\n\n` +
    `/** @public */\n` +
    `export const ICON_COMPONENTS: Readonly<Record<IconName, RavzIconComponent>> = Object.freeze({\n` +
    `${recordLines}\n` +
    `});\n\n` +
    `/** @public */\n` +
    `export type IconsExportTier = 'stable' | 'experimental' | 'internal';\n\n` +
    `/** @public */\n` +
    `export const ICONS_EXPORT_MANIFEST: ReadonlyArray<{ readonly symbol: string; readonly tier: IconsExportTier }> = Object.freeze([\n` +
    `  { symbol: 'ICON_METADATA', tier: 'stable' },\n` +
    `  { symbol: 'ICON_METADATA_BY_NAME', tier: 'stable' },\n` +
    `  { symbol: 'ICON_COMPONENTS', tier: 'stable' },\n` +
    `  { symbol: 'validateSafeIconPathData', tier: 'stable' },\n` +
    `  { symbol: 'ICONS_EXPORT_MANIFEST', tier: 'stable' },\n` +
    parsedEntries.map(({ meta }) => `  { symbol: '${toPascalIconName(meta.name)}', tier: 'stable' },`).join('\n') +
    `\n]);\n`;

  return files;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const checkOnly = process.argv.includes('--check');
  const manifestText = fs.readFileSync(MANIFEST_PATH, 'utf8');
  const manifest = JSON.parse(manifestText);
  const svgMap = new Map();
  for (const meta of manifest.icons) {
    const svgPath = path.join(SVG_DIR, `${meta.name}.svg`);
    if (fs.existsSync(svgPath)) {
      svgMap.set(meta.name, fs.readFileSync(svgPath, 'utf8'));
    }
  }
  const files = buildAllIconArtifacts(manifestText, svgMap);
  const pkgRoot = path.join(ROOT, 'packages/icons');

  if (checkOnly) {
    const drifted = [];
    for (const [rel, expected] of Object.entries(files)) {
      const target = path.join(pkgRoot, rel);
      if (!fs.existsSync(target) || fs.readFileSync(target, 'utf8') !== expected) {
        drifted.push(rel);
      }
    }
    if (drifted.length > 0) {
      console.error(`[icons-gen] DRIFT DETECTED in ${drifted.length} files (${drifted.slice(0, 5).join(', ')}). Run node tools/icons-gen/generate.mjs`);
      process.exit(1);
    }
    console.log(`[icons-gen] OK — ${manifest.icons.length} icons + geometry intermediate match contracts/icons/manifest.json with 0 drift.`);
  } else {
    fs.mkdirSync(ICONS_OUT_DIR, { recursive: true });
    fs.mkdirSync(path.dirname(GEOMETRY_OUT_PATH), { recursive: true });
    for (const [rel, content] of Object.entries(files)) {
      fs.writeFileSync(path.join(pkgRoot, rel), content, 'utf8');
    }
    console.log(`[icons-gen] Generated ${manifest.icons.length} React icon components + neutral geometry intermediate.`);
  }
}
