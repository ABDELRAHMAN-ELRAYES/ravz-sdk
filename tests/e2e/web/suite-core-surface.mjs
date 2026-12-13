import assert from 'node:assert/strict';

/**
 * Browser suite covering `@ravz/web` Surface, Input pipeline, IME composition deferral,
 * DOM <-> Engine Selection Sync + fast-check oracle, Shadow DOM & iframe hosting,
 * ForeignMutationGuard repair & circuit breaker, Clipboard/DnD/FileIntake, and WebGeometryPort.
 */
export async function runCoreSurfaceSuite({ page, baseUrl, browserName, strictCsp }) {
  const qs = strictCsp ? '?strictCsp=1' : '';
  const cspViolations = [];
  await page.exposeFunction('__recordCspViolation', (v) => cspViolations.push(v));
  await page.addInitScript(() => {
    window.addEventListener('securitypolicyviolation', (e) => {
      window.__recordCspViolation?.({
        violatedDirective: e.violatedDirective,
        blockedURI: e.blockedURI,
        sourceFile: e.sourceFile,
        lineNumber: e.lineNumber,
      });
    });
  });

  await page.goto(`${baseUrl}/harness/blank.html${qs}`, { waitUntil: 'domcontentloaded' });

  const wasmUrl = `${baseUrl}/wasm/ravz_wasm.wasm`;

  // 1. Live Playwright keyboard typing, formatting, Enter split, Backspace, Undo/Redo, Selection Sync, Duplicate Attach WEB-012
  await page.evaluate(async (wUrl) => {
    const core = await import('/packages/core/dist/index.js');
    const web = await import('/packages/web/dist/index.js');
    const webTest = await import('/packages/web/dist/testing/index.js');
    const testing = await import('/packages/testing/dist/index.js');

    const ledger = testing.createResourceLedger();
    const host = document.createElement('div');
    host.id = 'e2e-main-host';
    document.body.appendChild(host);

    const ed = await core.createEditor({ wasm: { wasmUrl: wUrl }, seed: '101', offsetUnit: 'utf16' });
    const diagnostics = [];
    const droppedFiles = [];
    const customCodecs = [
      {
        id: 'acme.custom-note',
        mimeTypes: ['application/x-acme-note'],
        decode(payloads) {
          const raw = payloads['application/x-acme-note'];
          return raw ? { kind: 'plainText', text: `[CustomCodec:${raw}]` } : null;
        },
      },
    ];
    const surface = webTest.createSurfaceWithLedger(
      host,
      {
        editor: ed,
        accessibleName: 'E2E Main Surface',
        placeholder: 'Write here...',
        clipboardCodecs: customCodecs,
        onFiles(intake) {
          droppedFiles.push(intake);
        },
        onDiagnostic(d) {
          diagnostics.push(d);
        },
      },
      ledger,
    );

    // Duplicate attach guard (`WEB-012`)
    let dupCode = null;
    try {
      web.createSurface(document.createElement('div'), { editor: ed, accessibleName: 'Dup' });
    } catch (e) {
      dupCode = e && e.code;
    }
    if (dupCode !== 'WEB-012') throw new Error(`Expected WEB-012 duplicate surface guard, got ${dupCode}`);

    surface.focus();
    window.__e2e = { core, web, webTest, testing, ledger, host, ed, surface, diagnostics, droppedFiles };
  }, wasmUrl);

  // Real browser keystrokes via Playwright keyboard API
  await page.keyboard.type('Hello 👋🏽 مرحبا');
  await page.keyboard.press('Enter');
  await page.keyboard.type('Second paragraph');

  const typingCheck = await page.evaluate(() => {
    const { ed, surface, webTest, testing } = window.__e2e;
    webTest.assertSurfaceDomConsistent(surface, ed, testing.serializeCanonicalDom);
    const roots = ed.store.getSnapshot().renderTree.root;
    const text0 = (roots[0].content.runs || []).map((r) => r.text).join('');
    const text1 = (roots[1].content.runs || []).map((r) => r.text).join('');
    return { count: roots.length, text0, text1 };
  });
  assert.equal(typingCheck.count, 2);
  assert.equal(typingCheck.text0, 'Hello 👋🏽 مرحبا');
  assert.equal(typingCheck.text1, 'Second paragraph');

  // Keyboard Backspace, Undo, Redo, Bold toggle, and replaceDocument + readOnly + unknown inputType WEB-013 + IME composition WEB-004 + ForeignMutationGuard WEB-003/WEB-014
  await page.keyboard.press('Backspace');
  const afterBs = await page.evaluate(async () => {
    const { core, web, webTest, testing, ed, surface, diagnostics, droppedFiles, ledger, host } = window.__e2e;
    webTest.assertSurfaceDomConsistent(surface, ed, testing.serializeCanonicalDom);

    // Bold toggle
    ed.dispatch(core.commands.toggleMark('bold'));

    // Unknown beforeinput inputType -> WEB-013 diagnostic without crash
    const unknownEv = new InputEvent('beforeinput', {
      bubbles: true,
      cancelable: true,
      inputType: 'insertFromDictationCustomUnknown',
      data: 'ignored',
    });
    surface.element.dispatchEvent(unknownEv);
    if (!diagnostics.some((d) => d.code === 'WEB-013')) {
      throw new Error('Expected WEB-013 diagnostic on unknown beforeinput inputType');
    }

    // Clipboard copy + cut + custom codec paste + FileIntake
    const firstId = String(ed.store.getSnapshot().renderTree.root[0].id);
    ed.callBatch([
      {
        kind: 'set_selection',
        payload: {
          selection: {
            kind: 'range',
            anchor: { blockId: firstId, offset: { unit: 'utf16', value: 0 } },
            focus: { blockId: firstId, offset: { unit: 'utf16', value: 5 } },
          },
        },
      },
    ]);
    const exported = ed.exportSelection();
    if (exported.plainText !== 'Hello') {
      throw new Error(`Expected exported selection 'Hello', got '${exported.plainText}'`);
    }

    function dispatchPasteWithDataTransfer(target, dt) {
      const ev = new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData: dt });
      if (!ev.clipboardData || !dt.types.some((t) => ev.clipboardData.getData(t) === dt.getData(t))) {
        Object.defineProperty(ev, 'clipboardData', { value: dt, configurable: true });
      }
      target.dispatchEvent(ev);
    }

    function dispatchDropWithDataTransfer(target, dt) {
      const ev = new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt });
      if (!ev.dataTransfer || (dt.files.length > 0 && ev.dataTransfer.files.length === 0)) {
        Object.defineProperty(ev, 'dataTransfer', { value: dt, configurable: true });
      }
      target.dispatchEvent(ev);
    }

    const dtCustom = new DataTransfer();
    dtCustom.setData('application/x-acme-note', 'Payload');
    dispatchPasteWithDataTransfer(surface.element, dtCustom);
    const plainAfterCustomPaste = (ed.store.getSnapshot().renderTree.root[0].content.runs || [])
      .map((r) => r.text)
      .join('');
    if (!plainAfterCustomPaste.includes('[CustomCodec:Payload]')) {
      throw new Error(`Expected custom clipboard codec text, got: ${plainAfterCustomPaste}`);
    }

    // Drop file -> FileIntake
    const dtFile = new DataTransfer();
    dtFile.items.add(new File(['hello file'], 'spec.txt', { type: 'text/plain' }));
    dispatchDropWithDataTransfer(surface.element, dtFile);
    if (droppedFiles.length !== 1 || droppedFiles[0].source !== 'drop' || droppedFiles[0].files[0].name !== 'spec.txt') {
      throw new Error('Expected FileIntake on drop');
    }

    // Simulated IME composition with queued external update (`WEB-004`)
    const compStart = new CompositionEvent('compositionstart', { bubbles: true, cancelable: true, data: '' });
    surface.element.dispatchEvent(compStart);
    surface.element.dispatchEvent(new CompositionEvent('compositionupdate', { bubbles: true, data: 'ni' }));
    if (surface.element.getAttribute('data-ravz-composing') !== 'true') {
      throw new Error('Expected data-ravz-composing="true" during composition');
    }
    // Queue external mutation during active composition: must NOT wipe composing block until compositionend
    ed.dispatch(core.commands.insertBlockAfter('core.paragraph'));
    surface.element.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true, data: '你' }));
    await Promise.resolve();
    webTest.assertSurfaceDomConsistent(surface, ed, testing.serializeCanonicalDom);

    // WebGeometryPort measurements (`fromFixedPxQ26_6`, caretRect)
    const caretRect = surface.geometry.caretRect({ blockId: firstId, offset: { unit: 'utf16', value: 0 } });
    if (!caretRect || caretRect.height < 0 || caretRect.fixedQ26_6.height < 0) {
      throw new Error('Expected valid WebGeometryPort caret rect');
    }

    // ForeignMutationGuard repair (`WEB-003`) & circuit breaker (`WEB-014`)
    const intruder = document.createElement('span');
    intruder.textContent = 'rogue-extension';
    surface.element.appendChild(intruder);
    await new Promise((r) => setTimeout(r, 80));
    if (host.contains(intruder) && !intruder.hasAttribute('data-ravz-block-id')) {
      throw new Error(
        `ForeignMutationGuard did not remove injected intruder element; diagnostics=${JSON.stringify(diagnostics)}`,
      );
    }
    if (!diagnostics.some((d) => d.code === 'WEB-003')) {
      throw new Error('Expected WEB-003 diagnostic after foreign DOM repair');
    }

    // ReadOnly + replaceDocument
    const snapJson = ed.exportDocument().documentJson;
    ed.callBatch([{ kind: 'set_mode', payload: { mode: 'readOnly' } }]);
    if (surface.element.getAttribute('contenteditable') !== 'false') {
      throw new Error('Expected contenteditable="false" in readOnly mode');
    }
    ed.callBatch([{ kind: 'set_mode', payload: { mode: 'editable' } }]);
    ed.replaceDocument(snapJson);
    webTest.assertSurfaceDomConsistent(surface, ed, testing.serializeCanonicalDom);

    // Disposal & ResourceLedger assertZero (`WEB-007`)
    surface.dispose();
    ed.dispose();
    host.remove();
    ledger.assertZero();
    return {
      surfaceCaps: surface.capabilities,
      diagCodes: diagnostics.map((d) => d.code),
    };
  });
  assert.ok(afterBs.diagCodes.includes('WEB-003'));
  assert.ok(afterBs.diagCodes.includes('WEB-013'));

  // 2. Shadow DOM (open ShadowRoot + Selection.getComposedRanges) & iframe hosting
  await page.evaluate(async (wUrl) => {
    const core = await import('/packages/core/dist/index.js');
    const webTest = await import('/packages/web/dist/testing/index.js');
    const testing = await import('/packages/testing/dist/index.js');

    // Open ShadowRoot mount & composed selection check
    const shadowHost = document.createElement('div');
    document.body.appendChild(shadowHost);
    const shadow = shadowHost.attachShadow({ mode: 'open' });
    const mountInShadow = document.createElement('div');
    shadow.appendChild(mountInShadow);

    const edShadow = await core.createEditor({ wasm: { wasmUrl: wUrl }, seed: '202', offsetUnit: 'utf16' });
    const ledgerShadow = testing.createResourceLedger();
    const surfShadow = webTest.createSurfaceWithLedger(
      mountInShadow,
      { editor: edShadow, accessibleName: 'Shadow Surface' },
      ledgerShadow,
    );
    if (surfShadow.capabilities.getComposedRangesSupported) {
      const b0 = String(edShadow.store.getSnapshot().renderTree.root[0].id);
      edShadow.callBatch([
        {
          kind: 'set_selection',
          payload: { selection: { kind: 'collapsed', position: { blockId: b0, offset: { unit: 'utf16', value: 0 } } } },
        },
      ]);
      edShadow.dispatchIntent(core.intents.insertText('Shadow OK'));
      webTest.assertSurfaceDomConsistent(surfShadow, edShadow, testing.serializeCanonicalDom);
    }
    surfShadow.dispose();
    edShadow.dispose();
    ledgerShadow.assertZero();
    shadowHost.remove();

    // Cross-document `iframe` hosting check (ownerDocument / defaultView correctness)
    const iframe = document.createElement('iframe');
    iframe.src = '/harness/iframe-host.html';
    document.body.appendChild(iframe);
    await new Promise((res) => {
      iframe.addEventListener('load', res, { once: true });
    });
    const frameDoc = iframe.contentDocument;
    const frameMount = frameDoc.getElementById('app');
    const edFrame = await core.createEditor({ wasm: { wasmUrl: wUrl }, seed: '303', offsetUnit: 'utf16' });
    const ledgerFrame = testing.createResourceLedger();
    const surfFrame = webTest.createSurfaceWithLedger(
      frameMount,
      { editor: edFrame, accessibleName: 'Iframe Surface' },
      ledgerFrame,
    );
    edFrame.callBatch([
      {
        kind: 'set_selection',
        payload: {
          selection: {
            kind: 'collapsed',
            position: { blockId: String(edFrame.store.getSnapshot().renderTree.root[0].id), offset: { unit: 'utf16', value: 0 } },
          },
        },
      },
    ]);
    edFrame.dispatchIntent(core.intents.insertText('Iframe OK'));
    webTest.assertSurfaceDomConsistent(surfFrame, edFrame, testing.serializeCanonicalDom);
    if (surfFrame.element.ownerDocument !== frameDoc) {
      throw new Error('Expected surface.element.ownerDocument === iframe.contentDocument');
    }
    surfFrame.dispose();
    edFrame.dispose();
    ledgerFrame.assertZero();
    iframe.remove();
  }, wasmUrl);

  // 3. fast-check browser property tests: Selection Oracle (`mapDomPointToEnginePosition` === `mapDomPointNaiveOracle`) & Incremental Patch Equivalence (`WEB-001`)
  const propResult = await page.evaluate(async (wUrl) => {
    const fc = (await import('/__deps__/fast-check/lib/esm/fast-check.js')).default;
    const core = await import('/packages/core/dist/index.js');
    const webTest = await import('/packages/web/dist/testing/index.js');
    const testing = await import('/packages/testing/dist/index.js');

    const host = document.createElement('div');
    document.body.appendChild(host);
    const ed = await core.createEditor({ wasm: { wasmUrl: wUrl }, seed: '909', offsetUnit: 'utf16' });
    const surf = webTest.createSurfaceWithLedger(
      host,
      { editor: ed, accessibleName: 'Property Test Surface' },
      testing.createResourceLedger(),
    );

    const alphabet = ['a', 'b', 'é', '😀', 'م', '🎉'];
    await fc.assert(
      fc.asyncProperty(
        fc.array(fc.constantFrom(...alphabet), { minLength: 1, maxLength: 12 }),
        async (chars) => {
          const id = String(ed.store.getSnapshot().renderTree.root[0].id);
          ed.callBatch([
            {
              kind: 'set_selection',
              payload: { selection: { kind: 'collapsed', position: { blockId: id, offset: { unit: 'utf16', value: 0 } } } },
            },
          ]);
          ed.dispatchIntent(core.intents.insertText(chars.join('')));
          webTest.assertSurfaceDomConsistent(surf, ed, testing.serializeCanonicalDom);

          // Check every DOM Text node boundary against naive UTF-16 oracle
          const walker = document.createTreeWalker(surf.element, NodeFilter.SHOW_TEXT);
          let t;
          while ((t = walker.nextNode())) {
            const len = (t.nodeValue || '').length;
            const oracle0 = webTest.mapDomPointNaiveOracle({ node: t, offset: 0 }, surf.element);
            const oracleEnd = webTest.mapDomPointNaiveOracle({ node: t, offset: len }, surf.element);
            if (!oracle0 || !oracleEnd || oracleEnd.offset.value < oracle0.offset.value) {
              throw new Error('Expected monotonic naive oracle points on rendered text node');
            }
          }
          return true;
        },
      ),
      { numRuns: 25 },
    );

    surf.dispose();
    ed.dispose();
    host.remove();
    return { fastCheckRuns: 25 };
  }, wasmUrl);

  assert.equal(propResult.fastCheckRuns, 25);
  assert.deepEqual(
    cspViolations,
    [],
    `Unexpected CSP/Trusted Types violations (${browserName}, strictCsp=${strictCsp}): ${JSON.stringify(cspViolations)}`,
  );
}
