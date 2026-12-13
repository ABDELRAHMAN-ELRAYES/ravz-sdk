import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');

function walkFiles(dir, exts, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'node_modules' || entry.name === 'target' || entry.name === 'dist' || entry.name === '.gradle') {
      continue;
    }
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walkFiles(full, exts, out);
    } else if (exts.some((ext) => entry.name.endsWith(ext))) {
      out.push(full);
    }
  }
  return out;
}

export function checkAllowedEdges(edgesMap, allowedEdges) {
  const violations = [];
  for (const [pkg, deps] of Object.entries(edgesMap)) {
    const allowed = new Set(allowedEdges[pkg] || []);
    for (const dep of deps) {
      if (!allowed.has(dep)) {
        violations.push(`Forbidden dependency edge: ${pkg} -> ${dep}`);
      }
    }
  }
  return violations;
}

export function checkBindingDependsOnlyOnApi(manifestText, label = 'bindings/Cargo.toml') {
  const violations = [];
  let inDeps = false;
  const found = [];
  for (const line of manifestText.split('\n')) {
    const trimmed = line.trim();
    if (/^\[dependencies\]/.test(trimmed)) {
      inDeps = true;
      continue;
    }
    if (/^\[/.test(trimmed)) {
      inDeps = false;
      continue;
    }
    if (inDeps && trimmed.length > 0 && !trimmed.startsWith('#')) {
      const m = trimmed.match(/^([a-zA-Z0-9_-]+)\s*=/);
      if (m) {
        found.push(m[1]);
        if (m[1] !== 'ravz-api') {
          violations.push(`Binding crate ${label} depends on '${m[1]}' instead of exclusively 'ravz-api' (§3.2 Rule 1)`);
        }
      }
    }
  }
  if (found.length === 0) {
    violations.push(`Binding crate ${label} must depend on 'ravz-api'`);
  }
  return violations;
}

export function checkNativeCoreNoUiFrameworkImports(dir) {
  const violations = [];
  for (const file of walkFiles(dir, ['.swift', '.kt'])) {
    const text = fs.readFileSync(file, 'utf8');
    if (/^\s*import\s+(?:UIKit|SwiftUI|AppKit|Combine|android\.view\.|androidx\.compose\.|kotlinx\.coroutines\.flow\.)/m.test(text)) {
      violations.push(`Headless native binding imports UI/reactive framework: ${file}`);
    }
  }
  return violations;
}

export function checkNoSpikeImports(dirs) {
  const violations = [];
  for (const dir of dirs) {
    for (const file of walkFiles(dir, ['.rs', '.ts', '.tsx', '.js', '.mjs', '.toml'])) {
      const text = fs.readFileSync(file, 'utf8');
      if (/(?:from\s+['"][^'"]*spikes\/|path\s*=\s*["'][^"']*spikes\/|ravz-toy-engine)/.test(text)) {
        violations.push(`Production file references spikes/: ${file}`);
      }
    }
  }
  return violations;
}

export function checkHeadlessNoCss(dir) {
  const violations = [];
  if (!fs.existsSync(dir)) return violations;
  for (const file of walkFiles(dir, ['.css', '.scss', '.less', '.ts', '.tsx', '.js', '.mjs'])) {
    if (file.endsWith('.css') || file.endsWith('.scss') || file.endsWith('.less')) {
      violations.push(`Headless package contains stylesheet: ${file}`);
      continue;
    }
    const text = fs.readFileSync(file, 'utf8');
    if (/import\s+(?:[^'"]+\s+from\s+)?['"][^'"]+\.(css|scss|less)['"]/.test(text)) {
      violations.push(`Headless package imports stylesheet: ${file}`);
    }
    if (/\badoptedStyleSheets\b/.test(text) || /createElement\(\s*['"]style['"]\s*\)/.test(text)) {
      violations.push(`Headless package injects stylesheet or <style> element: ${file}`);
    }
    if (/\.setAttribute\(\s*['"]style['"]/.test(text)) {
      violations.push(`Headless package writes inline style attribute string instead of CSSOM: ${file}`);
    }
  }
  return violations;
}

export function checkWebFrameworkFree(dir) {
  const violations = [];
  if (!fs.existsSync(dir)) return violations;
  for (const file of walkFiles(dir, ['.ts', '.tsx', '.js', '.mjs'])) {
    const text = fs.readFileSync(file, 'utf8');
    if (/(?:from|import)\s+['"](?:react|react-dom|vue|svelte|solid-js)(?:\/[^'"]*)?['"]/.test(text)) {
      violations.push(`Framework-free @ravz/web imports UI framework (§3.2 Rule 1): ${file}`);
    }
  }
  return violations;
}

export function checkForbiddenWebSinks(dir) {
  const violations = [];
  if (!fs.existsSync(dir)) return violations;
  const sinkPatterns = [
    { re: /\.\s*(?:innerHTML|outerHTML)\s*=/, name: 'innerHTML/outerHTML assignment' },
    { re: /\.\s*insertAdjacentHTML\s*\(/, name: 'insertAdjacentHTML' },
    { re: /\bdocument\.write\s*\(/, name: 'document.write' },
    { re: /\.\s*createContextualFragment\s*\(/, name: 'Range.createContextualFragment' },
    { re: /\.\s*srcdoc\s*=/, name: 'iframe.srcdoc assignment' },
    { re: /\bdangerouslySetInnerHTML\b/, name: 'React dangerouslySetInnerHTML' },
    { re: /(?:^|[^a-zA-Z0-9_$.])eval\s*\(/, name: 'eval()' },
    { re: /\bnew\s+Function\s*\(/, name: 'new Function()' },
  ];
  for (const file of walkFiles(dir, ['.ts', '.tsx', '.js', '.mjs'])) {
    const stripped = fs
      .readFileSync(file, 'utf8')
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/\/\/.*$/gm, '');
    for (const { re, name } of sinkPatterns) {
      if (re.test(stripped)) {
        violations.push(`Forbidden HTML/script sink (${name}, WEB-006): ${file}`);
      }
    }
  }
  return violations;
}

export function checkNoBareGlobalDomAccess(dir, allowSubdir = 'src/env') {
  const violations = [];
  if (!fs.existsSync(dir)) return violations;
  const normAllow = allowSubdir.replace(/\\/g, '/');
  for (const file of walkFiles(dir, ['.ts', '.tsx', '.js', '.mjs'])) {
    const rel = path.relative(dir, file).replace(/\\/g, '/');
    if (rel.startsWith(normAllow + '/') || rel === normAllow || file.endsWith('.d.ts')) {
      continue;
    }
    const stripped = fs
      .readFileSync(file, 'utf8')
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/\/\/.*$/gm, '');
    if (/(?:^|[^a-zA-Z0-9_$.])(?:window|document)\s*\./.test(stripped)) {
      violations.push(`Direct global window/document access outside ${allowSubdir} (WEB-009): ${file}`);
    }
  }
  return violations;
}

export function checkWebAndReactInwardDeps(webDir, reactDir) {
  const violations = [];
  for (const [label, dir] of [
    ['@ravz/web', webDir],
    ['@ravz/react', reactDir],
  ]) {
    if (!dir || !fs.existsSync(dir)) continue;
    for (const file of walkFiles(dir, ['.ts', '.tsx', '.js', '.mjs'])) {
      const rel = path.relative(dir, file).replace(/\\/g, '/');
      const text = fs.readFileSync(file, 'utf8');
      if (/from\s+['"]@ravz\/wasm(?:\/[^'"]*)?['"]/.test(text)) {
        violations.push(`${label} imports private @ravz/wasm carrier directly (§3.2 Rule 2): ${file}`);
      }
      if (label === '@ravz/web' && /from\s+['"]@ravz\/react(?:\/[^'"]*)?['"]/.test(text)) {
        violations.push(`@ravz/web imports upward @ravz/react (§3.2): ${file}`);
      }
      if (!rel.startsWith('src/testing/') && /from\s+['"]@ravz\/testing(?:\/[^'"]*)?['"]/.test(text)) {
        violations.push(`Production ${label} file imports private @ravz/testing (§3.2 Rule 9): ${file}`);
      }
      if (
        label === '@ravz/react' &&
        !rel.startsWith('src/primitives/') &&
        /(?:primitives\/internal|\.\.\/internal\/primitives)/.test(text)
      ) {
        violations.push(`Non-primitive file imports primitives/internal wrapper (§3.2 Rule 8): ${file}`);
      }
    }
  }
  return violations;
}

const ALLOWED_REACT_KIT_IMPORTS = new Set([
  '@ravz/react',
  '@ravz/tokens',
  '@ravz/icons',
  'react',
  'react-dom',
]);

export function checkReactKitBoundaries(kitDir) {
  const violations = [];
  if (!kitDir || !fs.existsSync(kitDir)) return violations;
  const srcDir = path.join(kitDir, 'src');
  if (!fs.existsSync(srcDir)) return violations;
  const importRe =
    /(?:^|\n)\s*(?:import|export)\s+(?:type\s+)?(?:[\s\S]*?\s+from\s+)?['"]([^'"]+)['"]/g;
  for (const file of walkFiles(srcDir, ['.ts', '.tsx', '.js', '.mjs'])) {
    const text = fs.readFileSync(file, 'utf8');
    let m;
    while ((m = importRe.exec(text)) !== null) {
      const spec = m[1];
      if (spec.startsWith('./') || spec.startsWith('../')) continue;
      if (ALLOWED_REACT_KIT_IMPORTS.has(spec)) continue;
      violations.push(
        `@ravz/react-kit imports forbidden module '${spec}' (allowed: @ravz/react, @ravz/tokens, @ravz/icons, react, react-dom): ${file}`,
      );
    }
  }
  return violations;
}

export function checkPublicEntryImportsOnly(dir) {
  const violations = [];
  for (const file of walkFiles(dir, ['.ts', '.tsx', '.js', '.mjs'])) {
    const text = fs.readFileSync(file, 'utf8');
    if (/from\s+['"]@ravz(?:-sdk)?\/[^/'"]+\/(?:src|internal|bridge|store|adapter)/.test(text)) {
      violations.push(`Deep internal package import forbidden: ${file}`);
    }
  }
  return violations;
}

export function checkReferenceExtensionUsesPublicApiOnly(dir) {
  const violations = [];
  if (!fs.existsSync(dir)) return violations;
  for (const file of walkFiles(dir, ['.rs', '.ts', '.tsx', '.js', '.mjs', '.toml'])) {
    const text = fs.readFileSync(file, 'utf8');
    if (/(?:\buse\s+ravz_(?:doc|editor|render|extension)\b|^\s*ravz-(?:doc|editor|render|extension)\s*=)/m.test(text)) {
      violations.push(`Reference extension bypasses public ravz-api / @ravz/core surface (§3.2 Rule 2): ${file}`);
    }
    if (/from\s+['"](?:@ravz(?:-sdk)?\/[^/'"]+\/(?:src|internal)|(?:\.\.\/)+(?:crates|packages\/[^/]+\/src\/internal))/.test(text)) {
      violations.push(`Reference extension imports internal SDK path (§3.2 Rule 2): ${file}`);
    }
  }
  return violations;
}

const FORBIDDEN_GRAPHICS_SHAPING_CRATES = new Set([
  'harfbuzz',
  'rustybuzz',
  'cosmic-text',
  'parley',
  'swash',
  'skia-safe',
  'tiny-skia',
  'wgpu',
  'vello',
  'femtovg',
  'web-sys',
  'js-sys',
  'wasm-bindgen',
  'uniffi',
  'uniffi_bindgen',
  'winit',
  'unicode-bidi',
  'unicode-linebreak',
]);

export function checkNoGraphicsOrShapingDeps(manifestText, label = 'Cargo.toml') {
  const violations = [];
  let inSection = false;
  for (const line of manifestText.split('\n')) {
    const trimmed = line.trim();
    if (/^\[((dev-|build-)?dependencies|workspace\.dependencies)\]/.test(trimmed)) {
      inSection = true;
      continue;
    }
    if (/^\[/.test(trimmed)) {
      inSection = false;
      continue;
    }
    if (inSection && trimmed.length > 0 && !trimmed.startsWith('#')) {
      const m = trimmed.match(/^([a-zA-Z0-9_-]+)\s*=/);
      if (m && FORBIDDEN_GRAPHICS_SHAPING_CRATES.has(m[1])) {
        violations.push(`Design-A / external FFI / platform crate forbidden in ${label}: ${m[1]}`);
      }
    }
  }
  return violations;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const allowedConfig = JSON.parse(fs.readFileSync(path.join(__dirname, 'allowed-edges.json'), 'utf8'));
  const spikeViolations = checkNoSpikeImports([
    path.join(ROOT, 'crates'),
    path.join(ROOT, 'bindings'),
    path.join(ROOT, 'packages'),
    path.join(ROOT, 'native'),
  ]);
  const entryViolations = checkPublicEntryImportsOnly(path.join(ROOT, 'packages'));
  const refExtViolations = [
    ...checkReferenceExtensionUsesPublicApiOnly(path.join(ROOT, 'apps/example-extension')),
    ...checkReferenceExtensionUsesPublicApiOnly(path.join(ROOT, 'apps/example-react-composable')),
    ...checkReferenceExtensionUsesPublicApiOnly(path.join(ROOT, 'apps/playground-web')),
  ];
  const cssViolations = [
    ...checkHeadlessNoCss(path.join(ROOT, 'packages/wasm')),
    ...checkHeadlessNoCss(path.join(ROOT, 'packages/core')),
    ...checkHeadlessNoCss(path.join(ROOT, 'packages/web')),
    ...checkHeadlessNoCss(path.join(ROOT, 'packages/react')),
  ];
  const webFrameworkViolations = checkWebFrameworkFree(path.join(ROOT, 'packages/web'));
  const sinkViolations = [
    ...checkForbiddenWebSinks(path.join(ROOT, 'packages/web')),
    ...checkForbiddenWebSinks(path.join(ROOT, 'packages/react')),
    ...checkForbiddenWebSinks(path.join(ROOT, 'packages/icons')),
    ...checkForbiddenWebSinks(path.join(ROOT, 'packages/react-kit')),
  ];
  const kitBoundaryViolations = checkReactKitBoundaries(path.join(ROOT, 'packages/react-kit'));
  const globalDomViolations = [
    ...checkNoBareGlobalDomAccess(path.join(ROOT, 'packages/web'), 'src/env'),
    ...checkNoBareGlobalDomAccess(path.join(ROOT, 'packages/react'), 'src/ssr.ts'),
  ];
  const inwardPkgViolations = checkWebAndReactInwardDeps(
    path.join(ROOT, 'packages/web'),
    path.join(ROOT, 'packages/react'),
  );
  const nativeUiViolations = checkNativeCoreNoUiFrameworkImports(path.join(ROOT, 'native'));

  // Parse workspace Cargo.toml dependency edges for crates/ and bindings/
  const actualEdges = {};
  const graphicsViolations = [];
  const bindingRuleViolations = [];
  for (const manifest of [
    'crates/ravz-doc/Cargo.toml',
    'crates/ravz-editor/Cargo.toml',
    'crates/ravz-render/Cargo.toml',
    'crates/ravz-extension/Cargo.toml',
    'crates/ravz-api/Cargo.toml',
    'crates/ravz-conformance/Cargo.toml',
    'bindings/wasm/Cargo.toml',
    'bindings/uniffi/Cargo.toml',
    'bindings/ffi/Cargo.toml',
  ]) {
    const raw = fs.readFileSync(path.join(ROOT, manifest), 'utf8');
    graphicsViolations.push(...checkNoGraphicsOrShapingDeps(raw, manifest));
    if (manifest.startsWith('bindings/')) {
      bindingRuleViolations.push(...checkBindingDependsOnlyOnApi(raw, manifest));
    }
    const nameMatch = raw.match(/^name\s*=\s*"([^"]+)"/m);
    if (!nameMatch) continue;
    const pkg = nameMatch[1];
    const deps = [];
    let inDeps = false;
    for (const line of raw.split('\n')) {
      if (/^\[dependencies\]/.test(line.trim())) {
        inDeps = true;
        continue;
      }
      if (/^\[/.test(line.trim())) {
        inDeps = false;
        continue;
      }
      if (inDeps) {
        const m = line.match(/^\s*(ravz-[a-z0-9_-]+)\s*=/);
        if (m) deps.push(m[1]);
      }
    }
    actualEdges[pkg] = deps;
  }

  const edgeViolations = checkAllowedEdges(actualEdges, allowedConfig.allowedEdges);
  const all = [
    ...spikeViolations,
    ...entryViolations,
    ...refExtViolations,
    ...cssViolations,
    ...webFrameworkViolations,
    ...sinkViolations,
    ...globalDomViolations,
    ...inwardPkgViolations,
    ...kitBoundaryViolations,
    ...nativeUiViolations,
    ...bindingRuleViolations,
    ...edgeViolations,
    ...graphicsViolations,
  ];
  if (all.length > 0) {
    console.error('[verify-phase0-rules] FAILED:\n' + all.join('\n'));
    process.exit(1);
  }
  console.log('[verify-phase0-rules] OK — allowed-edges, bindings->ravz-api, native headless isolation, spike isolation, and public entrypoint rules verified.');
}
