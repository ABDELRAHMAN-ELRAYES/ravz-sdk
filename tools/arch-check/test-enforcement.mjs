import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  checkAllowedEdges,
  checkBindingDependsOnlyOnApi,
  checkForbiddenWebSinks,
  checkHeadlessNoCss,
  checkNativeCoreNoUiFrameworkImports,
  checkNoBareGlobalDomAccess,
  checkNoGraphicsOrShapingDeps,
  checkNoSpikeImports,
  checkPublicEntryImportsOnly,
  checkReactKitBoundaries,
  checkReferenceExtensionUsesPublicApiOnly,
  checkWebAndReactInwardDeps,
  checkWebFrameworkFree,
} from './verify-phase0-rules.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const allowed = JSON.parse(fs.readFileSync(path.join(__dirname, 'allowed-edges.json'), 'utf8')).allowedEdges;

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'ravz-arch-fixtures-'));
try {
  // Rule 1: Allowed inward dependency edges (good vs violating)
  assert.equal(
    checkAllowedEdges(
      {
        'ravz-doc': [],
        'ravz-editor': ['ravz-doc'],
        'ravz-render': ['ravz-doc', 'ravz-editor'],
        'ravz-extension': ['ravz-doc', 'ravz-editor', 'ravz-render'],
        'ravz-api': ['ravz-doc', 'ravz-editor', 'ravz-render', 'ravz-extension'],
        'ravz-wasm': ['ravz-api'],
        'ravz-uniffi': ['ravz-api'],
      },
      allowed,
    ).length,
    0,
  );
  const badEdge = checkAllowedEdges({ 'ravz-doc': ['ravz-editor'] }, allowed);
  assert.ok(badEdge.length === 1 && badEdge[0].includes('ravz-doc -> ravz-editor'));
  const badRenderEdge = checkAllowedEdges({ 'ravz-editor': ['ravz-render'] }, allowed);
  assert.ok(badRenderEdge.length === 1 && badRenderEdge[0].includes('ravz-editor -> ravz-render'));
  const badExtUpward = checkAllowedEdges({ 'ravz-extension': ['ravz-api'] }, allowed);
  assert.ok(badExtUpward.length === 1 && badExtUpward[0].includes('ravz-extension -> ravz-api'));
  const badBindingExtBypass = checkAllowedEdges({ 'ravz-wasm': ['ravz-api', 'ravz-extension'] }, allowed);
  assert.ok(badBindingExtBypass.length === 1 && badBindingExtBypass[0].includes('ravz-wasm -> ravz-extension'));
  const badBindingBypass = checkAllowedEdges({ 'ravz-wasm': ['ravz-api', 'ravz-doc'] }, allowed);
  assert.ok(badBindingBypass.length === 1 && badBindingBypass[0].includes('ravz-wasm -> ravz-doc'));

  // Rule 1b (Phase 3/4 §3.2): Forbidden Design-A / external FFI dependency fixture
  const goodRenderToml = '[package]\nname = "ravz-render"\n[dependencies]\nravz-doc = { path = "../ravz-doc" }\nravz-editor = { path = "../ravz-editor" }\n';
  const badShapingToml = '[package]\nname = "ravz-render"\n[dependencies]\nrustybuzz = "0.14"\nwgpu = "22.0"\nwasm-bindgen = "0.2"\n';
  assert.equal(checkNoGraphicsOrShapingDeps(goodRenderToml, 'crates/ravz-render/Cargo.toml').length, 0);
  assert.equal(checkNoGraphicsOrShapingDeps(badShapingToml, 'crates/ravz-render/Cargo.toml').length, 3);

  // Rule 1c (Phase 4 §3.2 Rule 1): Binding crates depend ONLY on ravz-api (good vs violating)
  const goodBindToml = '[package]\nname = "ravz-wasm"\n[dependencies]\nravz-api = { path = "../../crates/ravz-api" }\n';
  const badBindToml = '[package]\nname = "ravz-wasm"\n[dependencies]\nravz-api = { path = "../../crates/ravz-api" }\nravz-editor = { path = "../../crates/ravz-editor" }\n';
  assert.equal(checkBindingDependsOnlyOnApi(goodBindToml, 'bindings/wasm/Cargo.toml').length, 0);
  assert.equal(checkBindingDependsOnlyOnApi(badBindToml, 'bindings/wasm/Cargo.toml').length, 1);

  // Rule 1d (Phase 4 §14.2): Native RavzCore modules remain UI/reactive-framework-free (good vs violating)
  const goodNative = path.join(tmp, 'native-good');
  const badNative = path.join(tmp, 'native-bad');
  fs.mkdirSync(goodNative, { recursive: true });
  fs.mkdirSync(badNative, { recursive: true });
  fs.writeFileSync(path.join(goodNative, 'RavzCore.swift'), 'import Foundation\n');
  fs.writeFileSync(path.join(badNative, 'RavzCore.swift'), 'import SwiftUI\n');
  assert.equal(checkNativeCoreNoUiFrameworkImports(goodNative).length, 0);
  assert.equal(checkNativeCoreNoUiFrameworkImports(badNative).length, 1);

  // Rule 2: Spike isolation (good vs violating)
  const goodProd = path.join(tmp, 'prod-good');
  const badProd = path.join(tmp, 'prod-bad');
  fs.mkdirSync(goodProd, { recursive: true });
  fs.mkdirSync(badProd, { recursive: true });
  fs.writeFileSync(path.join(goodProd, 'mod.ts'), 'export const x = 1;\n');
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
  fs.writeFileSync(path.join(goodImp, 'app.ts'), "import { createEditor } from '@ravz/core';\n");
  fs.writeFileSync(path.join(badImp, 'app.ts'), "import { RavzStore } from '@ravz/core/src/store';\n");
  assert.equal(checkPublicEntryImportsOnly(goodImp).length, 0);
  assert.equal(checkPublicEntryImportsOnly(badImp).length, 1);

  // Rule 4b (Phase 5 §3.2 Rule 2): Reference extensions depend ONLY on public ravz-api / @ravz/core (good vs violating)
  const goodRefExt = path.join(tmp, 'refext-good');
  const badRefExtRust = path.join(tmp, 'refext-bad-rs');
  const badRefExtTs = path.join(tmp, 'refext-bad-ts');
  fs.mkdirSync(goodRefExt, { recursive: true });
  fs.mkdirSync(badRefExtRust, { recursive: true });
  fs.mkdirSync(badRefExtTs, { recursive: true });
  fs.writeFileSync(path.join(goodRefExt, 'ext.ts'), "import { defineExtension } from '@ravz/core';\n");
  fs.writeFileSync(path.join(goodRefExt, 'lib.rs'), 'use ravz_api::RavzRuntime;\n');
  fs.writeFileSync(path.join(badRefExtRust, 'lib.rs'), 'use ravz_editor::EditorEngine;\n');
  fs.writeFileSync(path.join(badRefExtTs, 'ext.ts'), "import { x } from '@ravz/core/src/internal/foo';\n");
  assert.equal(checkReferenceExtensionUsesPublicApiOnly(goodRefExt).length, 0);
  assert.equal(checkReferenceExtensionUsesPublicApiOnly(badRefExtRust).length, 1);
  assert.equal(checkReferenceExtensionUsesPublicApiOnly(badRefExtTs).length, 1);

  // Rule 4c (Web & React Headless §3.2): Framework-free @ravz/web, forbidden sinks (WEB-006), no global DOM (WEB-009), inward deps
  const goodWeb = path.join(tmp, 'web-good');
  const badWebReact = path.join(tmp, 'web-bad-react');
  const badWebSink = path.join(tmp, 'web-bad-sink');
  const badWebGlobal = path.join(tmp, 'web-bad-global');
  const badWebWasm = path.join(tmp, 'web-bad-wasm');
  fs.mkdirSync(path.join(goodWeb, 'src/env'), { recursive: true });
  fs.mkdirSync(path.join(goodWeb, 'src/surface'), { recursive: true });
  fs.mkdirSync(badWebReact, { recursive: true });
  fs.mkdirSync(badWebSink, { recursive: true });
  fs.mkdirSync(path.join(badWebGlobal, 'src/surface'), { recursive: true });
  fs.mkdirSync(path.join(badWebWasm, 'src'), { recursive: true });

  fs.writeFileSync(path.join(goodWeb, 'src/env/dom.ts'), 'export const getDoc = (el: Node) => el.ownerDocument ?? document;\n');
  fs.writeFileSync(path.join(goodWeb, 'src/surface/mod.ts'), "import { createEditor } from '@ravz/core';\nexport const ok = (el: HTMLElement) => { el.textContent = 'safe'; el.style.whiteSpace = 'pre-wrap'; void createEditor; };\n");
  fs.writeFileSync(path.join(badWebReact, 'bad.ts'), "import { useState } from 'react';\n");
  fs.writeFileSync(path.join(badWebSink, 'sink.ts'), "export const xss = (el: HTMLElement, s: string) => { el.innerHTML = s; };\n");
  fs.writeFileSync(path.join(badWebGlobal, 'src/surface/leak.ts'), 'export const sel = () => document.getSelection();\n');
  fs.writeFileSync(path.join(badWebWasm, 'src/bypass.ts'), "import { instantiateRavzWasm } from '@ravz/wasm';\n");

  assert.equal(checkWebFrameworkFree(goodWeb).length, 0);
  assert.equal(checkWebFrameworkFree(badWebReact).length, 1);
  assert.equal(checkForbiddenWebSinks(goodWeb).length, 0);
  assert.equal(checkForbiddenWebSinks(badWebSink).length, 1);
  assert.equal(checkNoBareGlobalDomAccess(goodWeb, 'src/env').length, 0);
  assert.equal(checkNoBareGlobalDomAccess(badWebGlobal, 'src/env').length, 1);
  assert.equal(checkWebAndReactInwardDeps(goodWeb, null).length, 0);
  assert.equal(checkWebAndReactInwardDeps(badWebWasm, null).length, 1);

  const badStyleAttr = path.join(tmp, 'headless-bad-style-attr');
  fs.mkdirSync(badStyleAttr, { recursive: true });
  fs.writeFileSync(path.join(badStyleAttr, 'mod.ts'), "export const f = (el: Element) => el.setAttribute('style', 'color:red');\n");
  assert.equal(checkHeadlessNoCss(badStyleAttr).length, 1);

  // Rule 4d (Styled Kit Import Boundary): @ravz/react-kit imports ONLY @ravz/react, @ravz/tokens, @ravz/icons, react, react-dom
  const goodKit = path.join(tmp, 'kit-good');
  const badKitCore = path.join(tmp, 'kit-bad-core');
  const badKitDeep = path.join(tmp, 'kit-bad-deep');
  fs.mkdirSync(path.join(goodKit, 'src'), { recursive: true });
  fs.mkdirSync(path.join(badKitCore, 'src'), { recursive: true });
  fs.mkdirSync(path.join(badKitDeep, 'src'), { recursive: true });
  fs.writeFileSync(
    path.join(goodKit, 'src/ok.ts'),
    "import { useEditor } from '@ravz/react';\nimport { BoldIcon } from '@ravz/icons';\nimport { RAVZ_TOKENS } from '@ravz/tokens';\nvoid useEditor; void BoldIcon; void RAVZ_TOKENS;\n",
  );
  fs.writeFileSync(
    path.join(badKitCore, 'src/leak.ts'),
    "import { createEditor } from '@ravz/core';\nvoid createEditor;\n",
  );
  fs.writeFileSync(
    path.join(badKitDeep, 'src/deep.ts'),
    "import { x } from '@ravz/react/src/provider/provider';\nvoid x;\n",
  );
  assert.equal(checkReactKitBoundaries(goodKit).length, 0);
  assert.equal(checkReactKitBoundaries(badKitCore).length, 1);
  assert.equal(checkReactKitBoundaries(badKitDeep).length, 1);

  // Rule 5: Generated token AND protocol codegen drift checks fail when generated files are tampered
  for (const [targetFile, generatorScript] of [
    ['tools/tokens-gen/generated/tokens.css', 'tools/tokens-gen/generate.mjs'],
    ['tools/codegen/generated/dart/ravz_protocol_types.dart', 'tools/codegen/generate.mjs'],
  ]) {
    const absFile = path.join(ROOT, targetFile);
    const original = fs.readFileSync(absFile, 'utf8');
    try {
      fs.writeFileSync(absFile, original + '\n// manual tamper\n', 'utf8');
      let failedOnDrift = false;
      try {
        execFileSync(process.execPath, [path.join(ROOT, generatorScript), '--check'], { stdio: 'pipe' });
      } catch {
        failedOnDrift = true;
      }
      assert.ok(failedOnDrift, `${generatorScript} --check must fail when generated output is tampered`);
    } finally {
      fs.writeFileSync(absFile, original, 'utf8');
    }
  }

  console.log('[test-enforcement] OK — all Phase 0..4 enforcement rules proven against passing AND failing fixtures.');
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
