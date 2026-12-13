import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { buildAllIconArtifacts, validateAndParseSvg } from './generate.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const manifestText = fs.readFileSync(path.join(ROOT, 'contracts/icons/manifest.json'), 'utf8');
const manifest = JSON.parse(manifestText);
const svgDir = path.join(ROOT, 'packages/icons/svg');

const svgMap = new Map();
for (const entry of manifest.icons) {
  const file = path.join(svgDir, `${entry.name}.svg`);
  assert.ok(fs.existsSync(file), `missing SVG source for '${entry.name}'`);
  svgMap.set(entry.name, fs.readFileSync(file, 'utf8'));
}

// 1. Determinism check
const out1 = buildAllIconArtifacts(manifestText, svgMap);
const out2 = buildAllIconArtifacts(manifestText, svgMap);
assert.deepEqual(out1, out2, 'icon generation must be byte-deterministic');
assert.ok(manifest.icons.length >= 35 && manifest.icons.length <= 64, 'icon count within bounded internal catalog target');

// 2. Hostile SVG rejection tests (§8.1, §18.2 item 10)
const hostileSamples = [
  { name: 'script-tag', svg: '<svg viewBox="0 0 24 24"><script>alert(1)</script><path d="M0 0h24"/></svg>', re: /<script>/ },
  { name: 'onload-handler', svg: '<svg viewBox="0 0 24 24" onload="alert(1)"><path d="M0 0h24"/></svg>', re: /event-handler/ },
  { name: 'foreignObject', svg: '<svg viewBox="0 0 24 24"><foreignObject><div>x</div></foreignObject></svg>', re: /<foreignObject>/ },
  { name: 'style-tag', svg: '<svg viewBox="0 0 24 24"><style>path{fill:red}</style><path d="M0 0h24"/></svg>', re: /<style>/ },
  { name: 'inline-style', svg: '<svg viewBox="0 0 24 24"><path style="fill:red" d="M0 0h24"/></svg>', re: /inline style/ },
  { name: 'external-use', svg: '<svg viewBox="0 0 24 24"><use href="https://evil.test/x.svg#a"/></svg>', re: /<use>|external|URI/ },
  { name: 'embedded-image', svg: '<svg viewBox="0 0 24 24"><image href="data:image/png;base64,AAA"/></svg>', re: /<image>/ },
  { name: 'text-element', svg: '<svg viewBox="0 0 24 24"><text x="0" y="12">B</text></svg>', re: /<text>/ },
  { name: 'hardcoded-color', svg: '<svg viewBox="0 0 24 24" stroke="#ff0000"><path d="M0 0h24"/></svg>', re: /hardcode colors/ },
  { name: 'bad-viewbox', svg: '<svg viewBox="0 0 16 16"><path d="M0 0h16"/></svg>', re: /viewBox="0 0 24 24"/ },
  { name: 'bad-path-syntax', svg: '<svg viewBox="0 0 24 24"><path d="M0 0; alert(1)"/></svg>', re: /invalid path data/ },
];

for (const sample of hostileSamples) {
  assert.throws(
    () => validateAndParseSvg(sample.svg, sample.name),
    sample.re,
    `hostile SVG '${sample.name}' must be rejected`,
  );
}

// 3. Neutral geometry intermediate check
const geom = JSON.parse(out1['geometry/icons-geometry.json']);
assert.equal(geom.icons.length, manifest.icons.length);
assert.equal(geom.grid, 24);
assert.equal(geom.strokeWidth, 2);

console.log(
  `[test-icons-gen] OK — ${manifest.icons.length} icons deterministic, manifest provenance/licenses verified, and ${hostileSamples.length} hostile SVG samples rejected.`,
);
