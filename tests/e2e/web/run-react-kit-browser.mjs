import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { ROOT, startWebTestServer } from './test-server.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const playwright = require(path.join(ROOT, '.cache/web-test-deps/node_modules/playwright'));

const BASELINES_DIR = path.join(ROOT, 'tests/visual/baselines');
const MANIFEST_PATH = path.join(ROOT, 'tests/visual/baseline-manifest.json');
const UPDATE_BASELINES = process.argv.includes('--update-baselines') || !fs.existsSync(MANIFEST_PATH);

async function runKitBrowserSuite(browserName, baseUrl) {
  process.env.PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = '1';
  const browser = await playwright[browserName].launch({ headless: true });
  const version = browser.version();
  const capturedBaselines = [];

  try {
    const context = await browser.newContext({ viewport: { width: 1024, height: 720 }, deviceScaleFactor: 1 });
    const page = await context.newPage();

    const cspViolations = [];
    const pageErrors = [];
    page.on('pageerror', (e) => pageErrors.push(String(e)));
    page.on('console', (msg) => {
      if (msg.type() === 'error' && /Content Security Policy|TrustedHTML|TrustedScript/i.test(msg.text())) {
        cspViolations.push(msg.text());
      }
    });

    // 1. Mount <RavzEditor> under strict CSP (`style-src 'self'`, `'wasm-unsafe-eval'`, `require-trusted-types-for 'script'`)
    await page.goto(`${baseUrl}/harness/react-kit.html?strictCsp=kit`);
    const result = await page.evaluate(async () => {
      const React = await import('/__deps__/react.js');
      const ReactDOMClient = await import('/__deps__/react-dom-client.js');
      const Kit = await import('/packages/react-kit/dist/index.js');

      const app = document.getElementById('app');
      const root = ReactDOMClient.createRoot(app);
      let editorHandle = null;

      await new Promise((resolve) => {
        root.render(
          React.createElement(Kit.RavzEditor, {
            theme: 'light',
            toolbar: 'default',
            wasm: { wasmUrl: '/wasm/ravz_wasm.wasm' },
            layout: { height: 420, scrollMode: 'internal', contentWidth: 'readable', portal: 'root' },
            onReady: (h) => {
              editorHandle = h;
              resolve();
            },
          }),
        );
      });

      // Wait one frame for toolbar + surface to settle
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));

      const rootEl = document.querySelector('[data-ravz-root="true"]');
      const toolbarEl = document.querySelector('[data-ravz-part="toolbar"]');
      const surfaceEl = document.querySelector('[data-ravz-surface="true"]');
      const portalEl = rootEl?.querySelector('[data-ravz-portal="true"]');
      const handles = document.querySelectorAll('[data-ravz-part="block-handle"]');

      // Verify unsupported items (alignment, image without AssetAdapter) are absent
      const alignBtn = document.querySelector('button[aria-label*="Align"]');
      const imageBtn = document.querySelector('button[aria-label="Image"]');
      const boldBtn = document.querySelector('button[aria-label^="Bold"]');
      const undoBtn = document.querySelector('button[aria-label^="Undo"]');

      // Focus editor, insert text, toggle Bold via toolbar click (focus preserved!)
      editorHandle.focus();
      editorHandle.run({ name: 'InsertText', text: 'Hello Royal Purple Ravz' });
      await new Promise((r) => requestAnimationFrame(r));

      boldBtn?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
      boldBtn?.click();
      await new Promise((r) => requestAnimationFrame(r));
      editorHandle.run({ name: 'InsertText', text: ' Bold' });
      await new Promise((r) => requestAnimationFrame(r));

      const docAfterBold = editorHandle.getDocument();
      const boldPressed = boldBtn?.getAttribute('aria-pressed');
      const undoDisabledBefore = undoBtn?.getAttribute('aria-disabled');

      // Run axe-core WCAG 2.2 AA check on light mode
      const axeLight = await window.axe.run(app);

      return {
        hasRoot: Boolean(rootEl),
        hasToolbar: Boolean(toolbarEl),
        hasSurface: Boolean(surfaceEl),
        portalInsideRoot: Boolean(portalEl),
        handleCount: handles.length,
        alignAbsent: !alignBtn,
        imageAbsent: !imageBtn,
        boldPressed,
        undoDisabledBefore,
        docHasBoldMark: typeof docAfterBold === 'string' && docAfterBold.includes('"bold"'),
        axeLightViolations: axeLight.violations.map((v) => `${v.id}: ${v.help}`),
      };
    });

    assert.equal(pageErrors.length, 0, `${browserName}: page errors: ${pageErrors.join('; ')}`);
    assert.equal(cspViolations.length, 0, `${browserName}: strict CSP violations: ${cspViolations.join('; ')}`);
    assert.equal(result.hasRoot, true);
    assert.equal(result.hasToolbar, true);
    assert.equal(result.hasSurface, true);
    assert.equal(result.portalInsideRoot, true, 'portal defaults inside [data-ravz-root]');
    assert.ok(result.handleCount <= 1, 'single-instance block handle');
    assert.equal(result.alignAbsent, true, 'alignment omitted on built-in schema');
    assert.equal(result.imageAbsent, true, 'image omitted without AssetAdapter');
    assert.equal(result.boldPressed, 'true', 'Bold toggle reflects active engine mark');
    assert.equal(result.docHasBoldMark, true, 'Bold control writes real bold mark into canonical document');
    assert.deepEqual(result.axeLightViolations, [], `${browserName}: axe-core light violations`);

    // 2. Capture deterministic visual baselines & run axe-core across themes, RTL, pseudo-locale, and compact size (Chromium)
    const scenarios = [
      { id: 'light', theme: 'light', dir: 'ltr', locale: 'en', mode: 'en', width: 960 },
      { id: 'dark', theme: 'dark', dir: 'ltr', locale: 'en', mode: 'en', width: 960 },
      { id: 'high-contrast', theme: 'high-contrast', dir: 'ltr', locale: 'en', mode: 'en', width: 960 },
      { id: 'high-contrast-light', theme: 'high-contrast-light', dir: 'ltr', locale: 'en', mode: 'en', width: 960 },
      { id: 'rtl-arabic', theme: 'light', dir: 'rtl', locale: 'ar', mode: 'ar', width: 960 },
      { id: 'pseudo-locale', theme: 'light', dir: 'ltr', locale: 'en-XA', mode: 'pseudo', width: 960 },
      { id: 'compact', theme: 'light', dir: 'ltr', locale: 'en', mode: 'en', width: 420 },
    ];

    for (const sc of scenarios) {
      await page.setViewportSize({ width: sc.width, height: 600 });
      await page.goto(`${baseUrl}/harness/react-kit.html?strictCsp=kit`);
      const scRes = await page.evaluate(async (cfg) => {
        const React = await import('/__deps__/react.js');
        const ReactDOMClient = await import('/__deps__/react-dom-client.js');
        const Kit = await import('/packages/react-kit/dist/index.js');

        const messages =
          cfg.mode === 'ar'
            ? Kit.ARABIC_TEST_MESSAGES
            : cfg.mode === 'pseudo'
              ? Kit.createPseudoLocaleMessages()
              : undefined;

        const app = document.getElementById('app');
        const root = ReactDOMClient.createRoot(app);
        let handle = null;
        await new Promise((resolve) => {
          root.render(
            React.createElement(Kit.RavzEditor, {
              theme: cfg.theme,
              dir: cfg.dir,
              locale: cfg.locale,
              messages,
              toolbar: 'default',
              wasm: { wasmUrl: '/wasm/ravz_wasm.wasm' },
              layout: { height: 360, width: cfg.width - 32, scrollMode: 'internal' },
              onReady: (h) => {
                handle = h;
                resolve();
              },
            }),
          );
        });
        handle.run({ name: 'InsertText', text: cfg.dir === 'rtl' ? 'مرحبا بك في محرر رافز' : 'Ravz Complete Editor Visual Baseline' });
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const axeRes = await window.axe.run(app);
        const rootEl = document.querySelector('[data-ravz-root="true"]');
        return {
          sizeAttr: rootEl?.getAttribute('data-size'),
          themeAttr: rootEl?.getAttribute('data-ravz-theme'),
          dirAttr: rootEl?.getAttribute('data-dir'),
          violations: axeRes.violations.map((v) => `${v.id}: ${v.help}`),
        };
      }, sc);

      assert.deepEqual(scRes.violations, [], `${browserName}/${sc.id}: axe-core violations`);
      assert.equal(scRes.themeAttr, sc.theme);
      assert.equal(scRes.dirAttr, sc.dir);
      if (sc.id === 'compact') {
        assert.equal(scRes.sizeAttr, 'compact', 'narrow container sets data-size="compact"');
      }

      if (browserName === 'chromium') {
        fs.mkdirSync(BASELINES_DIR, { recursive: true });
        const pngBuf = await page.screenshot({ fullPage: false });
        const fileName = `${sc.id}.png`;
        const filePath = path.join(BASELINES_DIR, fileName);
        if (UPDATE_BASELINES) {
          fs.writeFileSync(filePath, pngBuf);
        }
        const sha256 = crypto.createHash('sha256').update(pngBuf).digest('hex').slice(0, 16);
        capturedBaselines.push({ id: sc.id, file: fileName, bytes: pngBuf.length, sha256, viewport: `${sc.width}x600` });
      }
    }

    // 3. No-kit-stylesheet accessibility proof (§7.1, §7.10)
    await page.setViewportSize({ width: 960, height: 600 });
    await page.goto(`${baseUrl}/harness/react-kit.html?noCss=1`);
    const noCssViolations = await page.evaluate(async () => {
      const React = await import('/__deps__/react.js');
      const ReactDOMClient = await import('/__deps__/react-dom-client.js');
      const Kit = await import('/packages/react-kit/dist/index.js');
      const app = document.getElementById('app');
      const root = ReactDOMClient.createRoot(app);
      await new Promise((resolve) => {
        root.render(
          React.createElement(Kit.RavzEditor, {
            wasm: { wasmUrl: '/wasm/ravz_wasm.wasm' },
            onReady: () => resolve(),
          }),
        );
      });
      await new Promise((r) => requestAnimationFrame(r));
      const res = await window.axe.run(app);
      return res.violations.map((v) => `${v.id}: ${v.help}`);
    });
    assert.deepEqual(noCssViolations, [], `${browserName}: no-stylesheet axe-core violations`);

    console.log(
      `[e2e-react-kit:${browserName} ${version}] OK — strict CSP + Trusted Types, engine controls, 7 theme/RTL/pseudo/compact axe-core runs (0 violations), and unstyled a11y passed.`,
    );
    return { browserName, version, capturedBaselines };
  } finally {
    await browser.close();
  }
}

const server = await startWebTestServer();
try {
  const results = [];
  for (const b of ['chromium', 'firefox']) {
    results.push(await runKitBrowserSuite(b, server.baseUrl));
  }
  const chromiumRes = results.find((r) => r.browserName === 'chromium');
  if (UPDATE_BASELINES && chromiumRes) {
    fs.writeFileSync(
      MANIFEST_PATH,
      `${JSON.stringify(
        {
          recordedAt: '2026-12-13',
          browser: `chromium ${chromiumRes.version}`,
          reviewPolicy: 'Human review required before updating baselines (Phase 7 §18.4)',
          baselines: chromiumRes.capturedBaselines,
        },
        null,
        2,
      )}\n`,
      'utf8',
    );
    console.log(`[visual-baselines] Recorded ${chromiumRes.capturedBaselines.length} PNG baselines under tests/visual/baselines/.`);
  }
} finally {
  await server.close();
}
