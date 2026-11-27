import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');

function walkFiles(dir, exts, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'node_modules' || entry.name === 'target' || entry.name === 'dist') continue;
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
  for (const file of walkFiles(dir, ['.css', '.scss', '.ts', '.tsx'])) {
    if (file.endsWith('.css') || file.endsWith('.scss')) {
      violations.push(`Headless package contains stylesheet: ${file}`);
      continue;
    }
    const text = fs.readFileSync(file, 'utf8');
    if (/import\s+['"][^'"]+\.(css|scss)['"]/.test(text)) {
      violations.push(`Headless package imports stylesheet: ${file}`);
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
        violations.push(`Design-A / platform crate forbidden in ${label}: ${m[1]}`);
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
  ]);
  const entryViolations = checkPublicEntryImportsOnly(path.join(ROOT, 'packages'));

  // Parse workspace Cargo.toml dependency edges for crates/ and bindings/
  const actualEdges = {};
  const graphicsViolations = [];
  for (const manifest of [
    'crates/ravz-doc/Cargo.toml',
    'crates/ravz-editor/Cargo.toml',
    'crates/ravz-render/Cargo.toml',
    'bindings/ffi/Cargo.toml',
    'crates/ravz-conformance/Cargo.toml',
  ]) {
    const raw = fs.readFileSync(path.join(ROOT, manifest), 'utf8');
    if (manifest.startsWith('crates/')) {
      graphicsViolations.push(...checkNoGraphicsOrShapingDeps(raw, manifest));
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
  const all = [...spikeViolations, ...entryViolations, ...edgeViolations, ...graphicsViolations];
  if (all.length > 0) {
    console.error('[verify-phase0-rules] FAILED:\n' + all.join('\n'));
    process.exit(1);
  }
  console.log('[verify-phase0-rules] OK — allowed-edges, spike isolation, and public entrypoint rules verified.');
}
