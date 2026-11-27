import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  checkAllowedEdges,
  checkHeadlessNoCss,
  checkNoGraphicsOrShapingDeps,
  checkNoSpikeImports,
  checkPublicEntryImportsOnly,
} from './verify-phase0-rules.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const allowed = JSON.parse(fs.readFileSync(path.join(__dirname, 'allowed-edges.json'), 'utf8')).allowedEdges;

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'ravz-arch-fixtures-'));
try {
  // Rule 1: Allowed inward dependency edges (good vs violating)
  assert.equal(
    checkAllowedEdges(
      { 'ravz-doc': [], 'ravz-editor': ['ravz-doc'], 'ravz-render': ['ravz-doc', 'ravz-editor'] },
      allowed,
    ).length,
    0,
  );
  const badEdge = checkAllowedEdges({ 'ravz-doc': ['ravz-editor'] }, allowed);
  assert.ok(badEdge.length === 1 && badEdge[0].includes('ravz-doc -> ravz-editor'));
  const badRenderEdge = checkAllowedEdges({ 'ravz-editor': ['ravz-render'] }, allowed);
  assert.ok(badRenderEdge.length === 1 && badRenderEdge[0].includes('ravz-editor -> ravz-render'));

  // Rule 1b (Phase 3 §3.2): Forbidden Design-A graphics / text-shaping / UI dependency fixture
  const goodRenderToml = '[package]\nname = "ravz-render"\n[dependencies]\nravz-doc = { path = "../ravz-doc" }\nravz-editor = { path = "../ravz-editor" }\n';
  const badShapingToml = '[package]\nname = "ravz-render"\n[dependencies]\nrustybuzz = "0.14"\nwgpu = "22.0"\n';
  assert.equal(checkNoGraphicsOrShapingDeps(goodRenderToml, 'crates/ravz-render/Cargo.toml').length, 0);
  assert.equal(checkNoGraphicsOrShapingDeps(badShapingToml, 'crates/ravz-render/Cargo.toml').length, 2);

  // Rule 2: Spike isolation (good vs violating)
  const goodProd = path.join(tmp, 'prod-good');
  const badProd = path.join(tmp, 'prod-bad');
  fs.mkdirSync(goodProd, { recursive: true });
  fs.mkdirSync(badProd, { recursive: true });
  fs.writeFileSync(path.join(goodProd, 'mod.ts'), "export const x = 1;\n");
  fs.writeFileSync(path.join(badProd, 'mod.ts'), "import { foo } from '../../spikes/toy-engine/x';\n");
  assert.equal(checkNoSpikeImports([goodProd]).length, 0);
  assert.equal(checkNoSpikeImports([badProd]).length, 1);

  // Rule 3: Headless package contains no CSS (good vs violating)
  const goodHeadless = path.join(tmp, 'headless-good');
  const badHeadless = path.join(tmp, 'headless-bad');
  fs.mkdirSync(goodHeadless, { recursive: true });
  fs.mkdirSync(badHeadless, { recursive: true });
  fs.writeFileSync(path.join(goodHeadless, 'index.ts'), 'export const headless = true;\n');
  fs.writeFileSync(path.join(badHeadless, 'style.css'), '.a { color: red; }\n');
  assert.equal(checkHeadlessNoCss(goodHeadless).length, 0);
  assert.equal(checkHeadlessNoCss(badHeadless).length, 1);

  // Rule 4: Public entrypoint imports only (good vs violating)
  const goodImp = path.join(tmp, 'imp-good');
  const badImp = path.join(tmp, 'imp-bad');
  fs.mkdirSync(goodImp, { recursive: true });
  fs.mkdirSync(badImp, { recursive: true });
  fs.writeFileSync(path.join(goodImp, 'app.ts'), "import { createEditor } from '@ravz-sdk/react';\n");
  fs.writeFileSync(path.join(badImp, 'app.ts'), "import { EditorStore } from '@ravz-sdk/react/src/store/EditorStore';\n");
  assert.equal(checkPublicEntryImportsOnly(goodImp).length, 0);
  assert.equal(checkPublicEntryImportsOnly(badImp).length, 1);

  // Rule 5: Generated token drift check can fail when a generated file is hand-edited
  const genCss = path.join(ROOT, 'tools/tokens-gen/generated/tokens.css');
  const original = fs.readFileSync(genCss, 'utf8');
  try {
    fs.writeFileSync(genCss, original + '/* manual tamper */\n', 'utf8');
    let failedOnDrift = false;
    try {
      execFileSync(process.execPath, [path.join(ROOT, 'tools/tokens-gen/generate.mjs'), '--check'], { stdio: 'pipe' });
    } catch {
      failedOnDrift = true;
    }
    assert.ok(failedOnDrift, 'tokens-gen --check must fail when generated output is tampered');
  } finally {
    fs.writeFileSync(genCss, original, 'utf8');
  }

  console.log('[test-enforcement] OK — all 5 enforcement rules proven against passing AND failing fixtures.');
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
