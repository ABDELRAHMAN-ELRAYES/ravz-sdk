import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const CORPUS = JSON.parse(
  fs.readFileSync(path.join(ROOT, 'tests/security/xss-corpus/corpus.json'), 'utf8'),
);

/**
 * Adversarial XSS, Trusted Types, URL scheme, Prototype Pollution & Resource Limit Browser Suite.
 */
export async function runSecurityXssSuite({ page, baseUrl, browserName, strictCsp }) {
  const qs = strictCsp ? '?strictCsp=1' : '';
  const cspViolations = [];
  await page.exposeFunction('__recordSecCspViolation', (v) => cspViolations.push(v));
  await page.addInitScript(() => {
    window.__ravzXss = undefined;
    window.addEventListener('securitypolicyviolation', (e) => {
      window.__recordSecCspViolation?.({
        violatedDirective: e.violatedDirective,
        blockedURI: e.blockedURI,
      });
    });
  });

  await page.goto(`${baseUrl}/harness/blank.html${qs}`, { waitUntil: 'domcontentloaded' });

  const secReport = await page.evaluate(
    async ({ wasmUrl, corpus }) => {
      const core = await import('/packages/core/dist/index.js');
      const web = await import('/packages/web/dist/index.js');
      const webTest = await import('/packages/web/dist/testing/index.js');
      const testing = await import('/packages/testing/dist/index.js');

      // 1. URL scheme allowlist verification
      for (const bad of corpus.unsafeUrls) {
        if (web.sanitizeLinkUrl(bad) !== null) {
          throw new Error(`sanitizeLinkUrl accepted unsafe URL: ${bad}`);
        }
      }
      for (const good of corpus.safeUrls) {
        if (web.sanitizeLinkUrl(good) === null) {
          throw new Error(`sanitizeLinkUrl rejected safe URL: ${good}`);
        }
      }
      for (const goodDataImg of corpus.safeDataImageUrls) {
        if (web.sanitizeAssetUrl(goodDataImg) === null) {
          throw new Error(`sanitizeAssetUrl rejected safe image data URL`);
        }
      }
      for (const badAsset of corpus.unsafeAssetUrls) {
        if (web.sanitizeAssetUrl(badAsset) !== null) {
          throw new Error(`sanitizeAssetUrl accepted unsafe asset URL: ${badAsset}`);
        }
      }

      // 2. Hostile text & clipboard payloads inside live Surface under strict CSP / Trusted Types
      const host = document.createElement('div');
      document.body.appendChild(host);
      const ed = await core.createEditor({ wasm: { wasmUrl }, seed: '777', offsetUnit: 'utf16' });
      const diagnostics = [];
      const surface = webTest.createSurfaceWithLedger(
        host,
        {
          editor: ed,
          accessibleName: 'Security Test Surface',
          onDiagnostic(d) {
            diagnostics.push(d);
          },
        },
        testing.createResourceLedger(),
      );

      for (const payload of corpus.textPayloads) {
        const root0 = String(ed.store.getSnapshot().renderTree.root[0].id);
        ed.callBatch([
          {
            kind: 'set_selection',
            payload: { selection: { kind: 'collapsed', position: { blockId: root0, offset: { unit: 'utf16', value: 0 } } } },
          },
        ]);
        ed.dispatchIntent(core.intents.insertText(payload));
        const unexpected = testing.scanDomForUnexpectedSinks(surface.element);
        if (unexpected.length > 0) {
          throw new Error(`Unexpected DOM sink detected after text payload: ${JSON.stringify(unexpected)}`);
        }
      }

      // 3. Oversized clipboard paste rejection (`LIM-WEB-CLIPBOARD-BYTES`)
      const bigDt = new DataTransfer();
      bigDt.setData('text/plain', 'A'.repeat(corpus.oversizedClipboardBytes));
      const bigPasteEv = new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData: bigDt });
      if (!bigPasteEv.clipboardData || bigPasteEv.clipboardData.getData('text/plain').length === 0) {
        Object.defineProperty(bigPasteEv, 'clipboardData', { value: bigDt, configurable: true });
      }
      surface.element.dispatchEvent(bigPasteEv);
      if (!diagnostics.some((d) => d.code === 'LIM-WEB-CLIPBOARD-BYTES')) {
        throw new Error('Expected LIM-WEB-CLIPBOARD-BYTES diagnostic on oversized clipboard paste');
      }

      // 4. Prototype-pollution immunity check on extension manifests (`EXT-001`)
      for (const extPayload of corpus.hostileExtensionPayloads) {
        const parsed = JSON.parse(extPayload.json);
        let rejected = false;
        try {
          core.defineExtension({
            id: 'acme.sec',
            version: '1.0.0',
            ravzApi: '^1.0',
            contributes: { bad: parsed },
          });
        } catch (err) {
          rejected = Boolean(err && err.code === 'EXT-001');
        }
        if (!rejected || ({}).polluted === true || ({}).ravzPolluted === true) {
          throw new Error(`Prototype pollution test failed for ${extPayload.name}`);
        }
      }

      const xssTriggered = window.__ravzXss !== undefined;
      surface.dispose();
      ed.dispose();
      host.remove();

      return {
        textPayloadsTested: corpus.textPayloads.length,
        unsafeUrlsTested: corpus.unsafeUrls.length,
        xssTriggered,
        objectPolluted: ({}).polluted === true,
      };
    },
    { wasmUrl: `${baseUrl}/wasm/ravz_wasm.wasm`, corpus: CORPUS },
  );

  assert.equal(secReport.xssTriggered, false, `XSS canary executed in ${browserName}`);
  assert.equal(secReport.objectPolluted, false);
  assert.deepEqual(
    cspViolations,
    [],
    `CSP/Trusted Types violation in ${browserName} (strictCsp=${strictCsp}): ${JSON.stringify(cspViolations)}`,
  );
}
