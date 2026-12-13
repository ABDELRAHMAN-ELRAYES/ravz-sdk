import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../../..');

function collectJsBytes(dir) {
  let buf = Buffer.alloc(0);
  if (!fs.existsSync(dir)) return buf;
  const walk = (d) => {
    for (const entry of fs.readdirSync(d, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      const full = path.join(d, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.name.endsWith('.js')) {
        buf = Buffer.concat([buf, fs.readFileSync(full)]);
      }
    }
  };
  walk(dir);
  return buf;
}

function measureBuffer(buf) {
  return {
    rawBytes: buf.length,
    gzipBytes: zlib.gzipSync(buf, { level: 9 }).length,
    brotliBytes: zlib.brotliCompressSync(buf).length,
  };
}

// 1. Tree-shaking proofs (§15.4)
const boldIconDist = fs.readFileSync(path.join(ROOT, 'packages/icons/dist/icons/bold.js'), 'utf8');
assert.ok(
  !boldIconDist.includes('./italic') && !boldIconDist.includes('../index'),
  'single icon module must NOT import any sibling icon or barrel',
);
assert.ok(boldIconDist.includes('/*#__PURE__*/'), 'icon module preserves /*#__PURE__*/ annotation');

const tokensDist = fs.readFileSync(path.join(ROOT, 'packages/tokens/dist/index.js'), 'utf8');
assert.ok(!tokensDist.includes('react'), '@ravz/tokens must NOT import React or any UI components');

// 2. Zero HTML-injection sinks scan in built dist/ output (§16.1)
const kitJsBuf = collectJsBytes(path.join(ROOT, 'packages/react-kit/dist'));
const kitJsText = kitJsBuf.toString('utf8');
for (const sink of ['dangerouslySetInnerHTML', 'innerHTML', 'insertAdjacentHTML', 'document.write', 'new Function']) {
  assert.ok(!kitJsText.includes(sink), `built @ravz/react-kit dist/ must not contain sink '${sink}'`);
}

// 3. Measure per-entry sizes (raw, gzip, brotli)
const tokensJs = measureBuffer(collectJsBytes(path.join(ROOT, 'packages/tokens/dist')));
const tokensCss = measureBuffer(fs.readFileSync(path.join(ROOT, 'packages/tokens/dist/tokens.css')));
const singleIcon = measureBuffer(fs.readFileSync(path.join(ROOT, 'packages/icons/dist/icons/bold.js')));
const allIconsJs = measureBuffer(collectJsBytes(path.join(ROOT, 'packages/icons/dist')));
const kitJs = measureBuffer(kitJsBuf);
const kitCss = measureBuffer(fs.readFileSync(path.join(ROOT, 'packages/react-kit/dist/styles.css')));

const baseline = {
  recordedAt: '2026-12-13',
  environment: {
    os: `${process.platform}-${process.arch}`,
    nodeVersion: process.version,
  },
  treeShaking: {
    singleIconImportsNoSiblings: true,
    tokensImportsNoReact: true,
    builtKitZeroHtmlSinks: true,
  },
  entries: {
    '@ravz/tokens (js)': tokensJs,
    '@ravz/tokens/tokens.css': tokensCss,
    '@ravz/icons/icons/bold (single icon)': singleIcon,
    '@ravz/icons (all 42 icons)': allIconsJs,
    '@ravz/react-kit (js)': kitJs,
    '@ravz/react-kit/styles.css': kitCss,
  },
  provisionalBudgetsGzipBytes: {
    status: 'PROVISIONAL',
    '@ravz/tokens (js)': 12000,
    '@ravz/icons/icons/bold (single icon)': 1024,
    '@ravz/icons (all 42 icons)': 15000,
    '@ravz/react-kit (js)': 45000,
    '@ravz/react-kit/styles.css': 12000,
  },
};

const outPath = path.join(ROOT, 'tests/perf/baselines/react-kit-bundle-and-render-baseline.json');
fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, `${JSON.stringify(baseline, null, 2)}\n`, 'utf8');

console.log(
  `[bench-react-kit-bundle] OK — tokens.js=${tokensJs.gzipBytes}B gz, singleIcon=${singleIcon.gzipBytes}B gz, all42Icons=${allIconsJs.gzipBytes}B gz, react-kit.js=${kitJs.gzipBytes}B gz, styles.css=${kitCss.gzipBytes}B gz (tree-shaking + zero-sink verified).`,
);
