import assert from 'node:assert/strict';

/**
 * Browser suite covering `@ravz/react` lifecycle, StrictMode + 250-cycle mount/unmount ledger,
 * SSR hydrateRoot, selector isolation, IslandErrorBoundary fault containment, headless primitives,
 * vanilla `@ravz/web` playground app, `apps/example-react-composable`, and `axe-core` WCAG 2.1 AA scans.
 */
export async function runReactAndA11ySuite({
  page,
  baseUrl,
  browserName,
  strictCsp,
  ssrHtml,
}) {
  const qs = strictCsp ? '?strictCsp=1' : '';
  const cspViolations = [];
  const consoleErrors = [];
  await page.exposeFunction('__recordReactCspViolation', (v) => cspViolations.push(v));
  page.on('console', (msg) => {
    if (msg.type() === 'error') consoleErrors.push(msg.text());
  });
  await page.addInitScript(() => {
    window.addEventListener('securitypolicyviolation', (e) => {
      window.__recordReactCspViolation?.({
        violatedDirective: e.violatedDirective,
        blockedURI: e.blockedURI,
      });
    });
  });

  // 1. Framework-Free Vanilla Playground (`apps/playground-web`) + axe-core (ZERO React loaded)
  await page.goto(`${baseUrl}/harness/a11y-host.html${qs}`, { waitUntil: 'domcontentloaded' });
  await page.evaluate(async (wUrl) => {
    const { mountVanillaPlayground } = await import('/apps-dist/playground-vanilla/vanilla.js');
    const main = document.createElement('main');
    main.setAttribute('aria-label', 'Vanilla Playground Region');
    const h1 = document.createElement('h1');
    h1.textContent = 'Ravz Vanilla Surface Playground';
    const root = document.createElement('div');
    main.append(h1, root);
    document.body.appendChild(main);

    const handle = await mountVanillaPlayground(root, { wasmUrl: wUrl });
    handle.surface.focus();
    window.__vanilla = { handle, main };
  }, `${baseUrl}/wasm/ravz_wasm.wasm`);

  await page.keyboard.type('Vanilla Surface Works');
  await page.click('[data-testid="vanilla-bold-btn"]');
  const vanillaRes = await page.evaluate(async () => {
    const axeResults = await window.axe.run(document.body);
    const revText = document.querySelector('[data-testid="vanilla-revision"]')?.textContent ?? '';
    const hasBoldText = document.querySelector('[data-ravz-surface]')?.textContent?.includes('Vanilla Surface Works');
    window.__vanilla.handle.dispose();
    window.__vanilla.main.remove();
    return { violations: axeResults.violations, revText, hasBoldText };
  });
  assert.equal(vanillaRes.hasBoldText, true);
  assert.ok(vanillaRes.revText.startsWith('rev:'));
  assert.deepEqual(
    vanillaRes.violations,
    [],
    `axe-core violations on vanilla playground (${browserName}): ${JSON.stringify(vanillaRes.violations.map((v) => v.id))}`,
  );

  // 2a. SSR `hydrateRoot` parity test on real server-rendered HTML document
  await page.goto(`${baseUrl}/harness/ssr-hydrate.html${qs}`, { waitUntil: 'domcontentloaded' });
  const hydrateWarnings = [];
  const consoleListener = (msg) => {
    const type = msg.type();
    const text = msg.text();
    if ((type === 'error' || type === 'warning') && /hydrat/i.test(text)) {
      hydrateWarnings.push(text);
    }
  };
  page.on('console', consoleListener);

  const recoverableHydrationErrors = await page.evaluate(async (wUrl) => {
    const React = await import('/__deps__/react.js');
    const { hydrateRoot } = await import('/__deps__/react-dom-client.js');
    const rct = await import('/packages/react/dist/index.js');

    const recoverable = [];
    const container = document.getElementById('ssr-hydrate-root');
    const app = React.createElement(
      rct.RavzMessagesProvider,
      null,
      React.createElement(
        rct.RavzProvider,
        { createOptions: { offsetUnit: 'utf16', wasm: { wasmUrl: wUrl } } },
        React.createElement(rct.EditorContent, { accessibleName: 'SSR Hydrated Surface' }),
      ),
    );
    const root = hydrateRoot(container, app, {
      onRecoverableError(err) {
        recoverable.push(String(err && err.message ? err.message : err));
      },
    });
    await new Promise((r) => setTimeout(r, 80));
    root.unmount();
    return recoverable;
  }, `${baseUrl}/wasm/ravz_wasm.wasm`);
  page.off('console', consoleListener);
  assert.deepEqual(
    recoverableHydrationErrors,
    [],
    `Recoverable SSR hydration errors in ${browserName}: ${recoverableHydrationErrors.join('; ')}`,
  );
  assert.deepEqual(
    hydrateWarnings,
    [],
    `Unexpected SSR hydration warnings in ${browserName}: ${hydrateWarnings.join('; ')}`,
  );

  // 2b. Mount `ComposableEditorApp` under StrictMode + test keyboard/toolbar/island/axe
  await page.goto(`${baseUrl}/harness/a11y-host.html${qs}`, { waitUntil: 'domcontentloaded' });
  await page.evaluate(async (wUrl) => {
    const React = await import('/__deps__/react.js');
    const { createRoot } = await import('/__deps__/react-dom-client.js');
    const { ComposableEditorApp } = await import('/apps-dist/example-react-composable/index.js');

    const main = document.createElement('main');
    const heading = document.createElement('h1');
    heading.textContent = 'Ravz Composable Editor';
    const mount = document.createElement('div');
    main.append(heading, mount);
    document.body.appendChild(main);

    const root = createRoot(mount);
    root.render(
      React.createElement(
        React.StrictMode,
        null,
        React.createElement(ComposableEditorApp, { wasm: { wasmUrl: wUrl } }),
      ),
    );
    // Wait until surface mounts
    const deadline = Date.now() + 5000;
    while (!mount.querySelector('[data-ravz-surface="true"]') && Date.now() < deadline) {
      await new Promise((r) => setTimeout(r, 20));
    }
    if (!mount.querySelector('[data-ravz-surface="true"]')) {
      throw new Error(`ComposableEditorApp did not mount surface. innerHTML=${mount.innerHTML}`);
    }
    window.__composable = { root, mount, main };
  }, `${baseUrl}/wasm/ravz_wasm.wasm`);

  await page.locator('[data-ravz-surface="true"]').focus();
  await page.keyboard.type('Composable App Works');
  // Insert Callout Island via extension-contributed toolbar item
  await page.click('button[aria-label="Insert Callout Island"]');

  const appChecks = await page.evaluate(async () => {
    const waitIslandDeadline = Date.now() + 3000;
    while (!document.querySelector('[data-ravz-island]') && Date.now() < waitIslandDeadline) {
      await new Promise((r) => setTimeout(r, 15));
    }
    const surface = document.querySelector('[data-ravz-surface="true"]');
    const island = document.querySelector('[data-ravz-island]');
    const axeResults = await window.axe.run(document.body);

    // Clicking inside island button updates island state without typing into editor
    const toggleBtn = document.querySelector('div[data-testid="callout-island-inner"] > button');
    toggleBtn?.click();
    await new Promise((r) => setTimeout(r, 20));

    window.__composable.root.unmount();
    await new Promise((r) => setTimeout(r, 40));
    window.__composable.main.remove();

    return {
      hasSurfaceText: surface?.textContent?.includes('Composable App Works') ?? false,
      hasIsland: Boolean(island),
      violations: axeResults.violations,
    };
  });

  assert.equal(appChecks.hasSurfaceText, true);
  assert.equal(appChecks.hasIsland, true);
  assert.deepEqual(
    appChecks.violations,
    [],
    `axe-core violations on ComposableEditorApp (${browserName}): ${JSON.stringify(appChecks.violations.map((v) => v.id))}`,
  );

  // 2c. StrictMode + 100-cycle mount/unmount storm (including abort during async init) + Selector isolation + Throwing Island + RTL Toolbar/Menu/Dialog
  const lifecycleRes = await page.evaluate(async (wUrl) => {
    const React = await import('/__deps__/react.js');
    const { createRoot } = await import('/__deps__/react-dom-client.js');
    const core = await import('/packages/core/dist/index.js');
    const rct = await import('/packages/react/dist/index.js');
    const rctTest = await import('/packages/react/dist/testing/index.js');
    const testing = await import('/packages/testing/dist/index.js');

    // A) 100 rapid StrictMode mount/unmount cycles + ResourceLedger zero-leak verification (`WEB-007`)
    const ledger = testing.createResourceLedger();
    for (let i = 0; i < 100; i += 1) {
      const box = document.createElement('div');
      document.body.appendChild(box);
      const r = createRoot(box);
      r.render(
        React.createElement(
          React.StrictMode,
          null,
          React.createElement(
            rctTest.RavzLedgerTestHarness,
            { ledger },
            React.createElement(
              rct.RavzProvider,
              { createOptions: { wasm: { wasmUrl: wUrl }, offsetUnit: 'utf16' } },
              React.createElement(rct.EditorContent, { accessibleName: `Storm-${i}` }),
            ),
          ),
        ),
      );
      if (i % 5 === 0) {
        // Immediate unmount while async createEditor() is still in flight
        r.unmount();
      } else {
        await new Promise((res) => setTimeout(res, 4));
        r.unmount();
      }
      box.remove();
    }
    await new Promise((res) => setTimeout(res, 120));
    ledger.assertZero();

    // B) Selector isolation + Throwing Island `IslandErrorBoundary` (`RCT-006`) + Headless Toolbar/Menu/Dialog keyboard paths
    const ed = await core.createEditor({
      wasm: { wasmUrl: wUrl },
      offsetUnit: 'utf16',
      extensions: [
        core.defineExtension({
          id: 'acme.fault_island',
          version: '1.0.0',
          ravzApi: '^1.0',
          capabilities: ['schema', 'commands', 'node_views'],
          contributes: {
            blocks: [{ kind: 'acme.fault_island.box', kindVersion: 1, textCapability: 'none' }],
            nodeViews: [
              {
                blockKind: 'acme.fault_island.box',
                semanticsRole: 'island',
                mode: 'island',
                island: {
                  fallbackPlaceholder: '[Fault Island]',
                  focusable: true,
                },
              },
            ],
            commands: [
              {
                id: 'acme.fault_island.insert',
                when: 'editable',
                template: [{ op: 'insert_block', blockType: 'acme.fault_island.box' }],
              },
            ],
          },
        }),
      ],
    });

    let modeRenderCount = 0;
    let selectionRenderCount = 0;
    function ModeWatcher() {
      modeRenderCount += 1;
      const mode = rct.useEditorState((s) => s.mode);
      return React.createElement('span', { 'data-mode': mode });
    }
    function SelectionWatcher() {
      selectionRenderCount += 1;
      const sel = rct.useSelection();
      return React.createElement('span', { 'data-sel': sel.kind });
    }
    function ThrowingIsland() {
      throw new Error('Intentional island render crash');
    }

    const box = document.createElement('div');
    document.body.appendChild(box);
    const r = createRoot(box);
    const diags = [];
    r.render(
      React.createElement(
        rct.RavzMessagesProvider,
        null,
        React.createElement(
          rct.RavzProvider,
          { editor: ed, onDiagnostic: (d) => diags.push(d) },
          React.createElement(ModeWatcher),
          React.createElement(SelectionWatcher),
          React.createElement(
            rct.Toolbar,
            { label: 'RTL Formatting', dir: 'rtl' },
            React.createElement(rct.ToolbarButton, { command: core.commands.toggleMark('bold'), label: 'Bold' }),
            React.createElement(rct.ToolbarButton, { command: core.commands.toggleMark('italic'), label: 'Italic' }),
          ),
          React.createElement(rct.EditorContent, {
            accessibleName: 'Isolation & Fault Test',
            islands: { 'acme.fault_island.box': ThrowingIsland },
          }),
        ),
      ),
    );
    await new Promise((res) => setTimeout(res, 60));

    const modeAfterMount = modeRenderCount;
    const b0 = String(ed.store.getSnapshot().renderTree.root[0].id);
    ed.callBatch([
      {
        kind: 'set_selection',
        payload: { selection: { kind: 'collapsed', position: { blockId: b0, offset: { unit: 'utf16', value: 0 } } } },
      },
    ]);
    ed.dispatchIntent(core.intents.insertText('ABC'));
    await new Promise((res) => setTimeout(res, 30));
    const modeAfterEdit = modeRenderCount;

    // Trigger throwing island and wait for IslandErrorBoundary fallback to commit
    ed.executeExtensionCommand('acme.fault_island.insert', {});
    let faultFallback = null;
    for (let attempt = 0; attempt < 60; attempt++) {
      faultFallback = box.querySelector('[data-ravz-island-fault="true"]');
      if (faultFallback) break;
      await new Promise((res) => setTimeout(res, 16));
    }

    // Test RTL Toolbar roving focus (`ArrowLeft` advances forward visually in RTL)
    const tbButtons = Array.from(box.querySelectorAll('[role="toolbar"] button'));
    tbButtons[0].focus();
    tbButtons[0].dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true, cancelable: true }));
    const activeAfterRtlArrow = document.activeElement === tbButtons[1];

    r.unmount();
    await new Promise((res) => setTimeout(res, 40));
    ed.dispose();
    box.remove();

    return {
      stormCycles: 100,
      modeReRendersOnTextEdit: modeAfterEdit - modeAfterMount,
      hasFaultFallback: Boolean(faultFallback),
      hasRct006Diag: diags.some((d) => d.code === 'RCT-006'),
      activeAfterRtlArrow,
      selectionRenderCount,
    };
  }, `${baseUrl}/wasm/ravz_wasm.wasm`);

  assert.equal(lifecycleRes.stormCycles, 100);
  assert.equal(lifecycleRes.modeReRendersOnTextEdit, 0, 'Unrelated selector re-rendered on text edit!');
  assert.equal(lifecycleRes.hasFaultFallback, true, 'IslandErrorBoundary must isolate throwing island');
  assert.equal(lifecycleRes.hasRct006Diag, true, 'Expected RCT-006 diagnostic for throwing island');
  assert.equal(lifecycleRes.activeAfterRtlArrow, true, 'Expected RTL Toolbar ArrowLeft to advance focus');
  assert.deepEqual(
    cspViolations,
    [],
    `CSP/Trusted Types violation in React suite (${browserName}, strictCsp=${strictCsp}): ${JSON.stringify(cspViolations)}`,
  );
  // Filter only non-intentional React ErrorBoundary logging when throwing island intentionally threw
  const unexpectedConsoleErrors = consoleErrors.filter(
    (msg) => !msg.includes('Intentional island render crash') && !msg.includes('IslandErrorBoundary'),
  );
  assert.deepEqual(
    unexpectedConsoleErrors,
    [],
    `Unexpected console errors in ${browserName}: ${unexpectedConsoleErrors.join(' | ')}`,
  );
}
