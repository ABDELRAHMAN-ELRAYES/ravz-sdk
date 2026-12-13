import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadPlaywright, startWebTestServer } from '../../e2e/web/test-server.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const RENDER_VECTORS_DIR = path.join(ROOT, 'contracts/vectors/render');

function readVectors(subdir) {
  const dir = path.join(RENDER_VECTORS_DIR, subdir);
  return fs
    .readdirSync(dir)
    .filter((f) => f.endsWith('.json'))
    .sort()
    .map((f) => JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')));
}

async function runForBrowser(browserType, browserName, baseUrl) {
  const browser = await browserType.launch({ headless: true });
  try {
    const context = await browser.newContext();
    const page = await context.newPage();
    const pageErrors = [];
    page.on('pageerror', (err) => pageErrors.push(err.message));

    await page.goto(`${baseUrl}/harness/blank.html?strictCsp=1`, { waitUntil: 'domcontentloaded' });

    const treeVectors = readVectors('tree');
    const patchVectors = readVectors('patches-epochs');
    const styleA11yVectors = readVectors('style-a11y');
    const viewVectors = readVectors('views');

    const report = await page.evaluate(
      async ({ wasmUrl, treeVectors, patchVectors, styleA11yVectors, viewVectors }) => {
        const core = await import('/packages/core/dist/index.js');
        const web = await import('/packages/web/dist/index.js');
        const webTesting = await import('/packages/web/dist/testing/index.js');
        const testing = await import('/packages/testing/dist/index.js');

        const { DomRenderer } = webTesting;
        const { fromFixedPxQ26_6, toFixedPxQ26_6, createSurface, DEFAULT_ENGLISH_MESSAGES } = web;
        const { serializeCanonicalDom } = testing;

        const results = [];

        function makeRendererRoot(supportedIslandKinds = new Set()) {
          const host = document.createElement('div');
          host.setAttribute('data-ravz-surface', 'true');
          document.body.appendChild(host);
          const mounted = new Map();
          const renderer = new DomRenderer({
            doc: document,
            rootEl: host,
            messages: DEFAULT_ENGLISH_MESSAGES,
            islands: {
              isSupported(kind) {
                return supportedIslandKinds.has(kind);
              },
              mountOrUpdate(blockId, kind, container, props, editable) {
                mounted.set(blockId, { blockId, kind, container, props, editable });
              },
              unmount(blockId) {
                mounted.delete(blockId);
              },
              getMounted(blockId) {
                return mounted.get(blockId);
              },
              getAllMounted() {
                return mounted;
              },
              dispose() {
                mounted.clear();
              },
            },
          });
          return { host, renderer, mounted };
        }

        function mapVectorBlockToMirror(b, allBlocks, extraCustomKinds = new Set()) {
          const idStr = String(b.id);
          const children = allBlocks
            .filter((child) => String(child.parent ?? '') === idStr)
            .map((child) => mapVectorBlockToMirror(child, allBlocks, extraCustomKinds));
          const kind = String(b.kind || 'core.paragraph');
          const props = b.props || b.properties || {};
          const text = typeof b.text === 'string' ? b.text : '';
          const isUnknown = kind.startsWith('future_ext.') || kind === 'acme.unknown_widget';
          const roleMap = {
            'core.paragraph': 'block.paragraph',
            'core.heading': 'block.heading',
            'core.todo_item': 'block.todo',
            'core.toggle': 'block.toggle',
            'core.image': 'block.image',
            'core.divider': 'block.divider',
            'ext.diagram': 'block.island_frame',
          };
          const semanticsRoleMap = {
            'core.heading': 'heading',
            'core.todo_item': 'checkboxItem',
            'core.toggle': 'disclosure',
            'core.image': 'image',
            'core.divider': 'separator',
          };
          const viewClass = isUnknown
            ? 'placeholder'
            : extraCustomKinds.has(kind) || kind === 'ext.diagram'
              ? 'island'
              : kind === 'core.divider' || kind === 'core.image'
                ? 'void'
                : 'text';
          return {
            id: idStr,
            kind,
            role: isUnknown ? 'block.unsupported' : (roleMap[kind] || 'block.paragraph'),
            class: viewClass,
            editable: !isUnknown && viewClass === 'text',
            attrs: props,
            semantics: {
              role: semanticsRoleMap[kind] || (kind === 'ext.diagram' ? 'region' : 'paragraph'),
              level: kind === 'core.heading' ? Number(props.level ?? 1) : undefined,
              name: kind === 'core.image' ? props.alt : undefined,
              state: {
                checked: kind === 'core.todo_item' ? Boolean(props.checked) : undefined,
                expanded: kind === 'core.toggle' ? props.collapsed_default !== true : undefined,
                readOnly: false,
              },
            },
            content:
              kind === 'core.image'
                ? {
                    mode: 'void',
                    void: { uri: props.uri, alt: props.alt },
                  }
                : viewClass === 'void' || viewClass === 'island' || isUnknown
                  ? {
                      mode: isUnknown ? 'placeholder' : viewClass,
                      fallbackText: isUnknown ? `Unsupported: ${kind}` : '[Island]',
                    }
                  : {
                      mode: 'richText',
                      runs: text.length > 0 ? [{ text, styles: [], link: null, atom: null, hardBreak: false }] : [],
                    },
            children,
          };
        }

        function preorderDomBlockIds(rootEl) {
          return Array.from(rootEl.querySelectorAll('[data-ravz-block-id]')).map((el) =>
            Number(el.getAttribute('data-ravz-block-id')),
          );
        }

        // 1. Tree vectors (`tree/`)
        for (const vec of treeVectors) {
          const { host, renderer } = makeRendererRoot();
          try {
            const topBlocks = (vec.input.blocks || []).filter((b) => b.parent === undefined || b.parent === null);
            const tree = {
              epoch: 1,
              context: {},
              root: topBlocks.map((b) => mapVectorBlockToMirror(b, vec.input.blocks || [])),
            };
            renderer.applyReset(tree);
            const domIds = preorderDomBlockIds(host);
            if (Array.isArray(vec.expected?.preorderIds)) {
              const expIds = vec.expected.preorderIds.map(Number);
              if (JSON.stringify(domIds) !== JSON.stringify(expIds)) {
                throw new Error(`${vec.id}: expected DOM preorder ${JSON.stringify(expIds)}, got ${JSON.stringify(domIds)}`);
              }
            }
            if (vec.id === 'render-tree-004') {
              const placeholder = host.querySelector('[data-ravz-block-id="10"]');
              if (!placeholder || placeholder.getAttribute('data-ravz-block-class') !== 'placeholder') {
                throw new Error('render-tree-004: missing non-editable placeholder DOM projection');
              }
            }
            results.push({ id: vec.id, status: 'pass' });
          } finally {
            host.remove();
          }
        }

        // 2. Patch & Epoch vectors (`patches-epochs/`)
        for (const vec of patchVectors) {
          const { host, renderer } = makeRendererRoot();
          try {
            const topBlocks = (vec.input.blocks || []).filter((b) => b.parent === undefined || b.parent === null);
            const initialTree = {
              epoch: 1,
              context: {},
              root: topBlocks.map((b) => mapVectorBlockToMirror(b, vec.input.blocks || [])),
            };
            renderer.applyReset(initialTree);
            const snapshotBefore = serializeCanonicalDom(host);

            if (vec.expected_error === 'PATCH_INVALID' && Array.isArray(vec.input.ops)) {
              let caughtCode = null;
              try {
                renderer.applyUpdate({
                  fromEpoch: 1,
                  toEpoch: 2,
                  mode: 'incremental',
                  contentOps: vec.input.ops,
                });
              } catch (err) {
                caughtCode = err && err.code ? err.code : String(err);
              }
              if (caughtCode !== 'PATCH_INVALID') {
                throw new Error(`${vec.id}: expected PATCH_INVALID, got ${caughtCode}`);
              }
              if (serializeCanonicalDom(host) !== snapshotBefore) {
                throw new Error(`${vec.id}: failed PATCH_INVALID mutated prior DOM (REN-004 atomicity violated)`);
              }
            } else if (vec.id === 'render-epoch-001' || vec.id === 'render-epoch-002') {
              let resyncThrown = false;
              try {
                renderer.applyUpdate({ fromEpoch: 99, toEpoch: 100, mode: 'incremental', contentOps: [] });
              } catch (err) {
                resyncThrown = err && err.code === 'RESYNC_REQUIRED';
              }
              if (!resyncThrown) {
                throw new Error(`${vec.id}: epoch mismatch did not raise RESYNC_REQUIRED (REN-014)`);
              }
            } else if (vec.id === 'render-update-001') {
              // Drive real WASM editor for text.edit minimality & DOM reset equivalence (`REN-005`)
              const ed = await core.createEditor({ wasm: { wasmUrl }, offsetUnit: 'utf16' });
              const surfHost = document.createElement('div');
              document.body.appendChild(surfHost);
              const surface = createSurface(surfHost, { editor: ed, accessibleName: 'Vector Update Check' });
              try {
                const firstId = String(ed.store.getSnapshot().renderTree.root[0].id);
                ed.callBatch([
                  {
                    kind: 'set_selection',
                    payload: { selection: { kind: 'collapsed', position: { blockId: firstId, offset: { unit: 'utf16', value: 0 } } } },
                  },
                ]);
                ed.dispatchIntent(core.intents.insertText('Alpha'));
                ed.dispatchIntent(core.intents.insertText('!'));
                webTesting.assertSurfaceDomConsistent(surface, ed, serializeCanonicalDom);
              } finally {
                surface.dispose();
                ed.dispose();
                surfHost.remove();
              }
            }
            results.push({ id: vec.id, status: 'pass' });
          } finally {
            host.remove();
          }
        }

        // 3. A11y & Style Q26.6 vectors (`style-a11y/`)
        for (const vec of styleA11yVectors) {
          if (vec.input.call === 'style.resolve') {
            if (typeof vec.expected?.fontSize64 === 'number') {
              const fontPx = fromFixedPxQ26_6(vec.expected.fontSize64);
              const roundtrip = toFixedPxQ26_6(fontPx);
              if (roundtrip !== vec.expected.fontSize64) {
                throw new Error(`${vec.id}: Q26.6 conversion mismatch ${roundtrip} != ${vec.expected.fontSize64}`);
              }
            }
            results.push({ id: vec.id, status: 'pass' });
            continue;
          }
          const { host, renderer } = makeRendererRoot();
          try {
            const topBlocks = (vec.input.blocks || []).filter((b) => b.parent === undefined || b.parent === null);
            const tree = {
              epoch: 1,
              context: {},
              root: topBlocks.map((b) => mapVectorBlockToMirror(b, vec.input.blocks || [])),
            };
            renderer.applyReset(tree);
            if (vec.id === 'render-a11y-001') {
              const h = host.querySelector('[data-ravz-block-id="1"]');
              const todo = host.querySelector('[data-ravz-block-id="2"]');
              const disc = host.querySelector('[data-ravz-block-id="3"]');
              const imgWrap = host.querySelector('[data-ravz-block-id="4"]');
              const imgEl = imgWrap ? imgWrap.querySelector('img') : null;
              const sep = host.querySelector('[data-ravz-block-id="5"]');
              if (!h || h.tagName.toLowerCase() !== 'h2') {
                throw new Error('render-a11y-001: heading tag mismatch (expected h2)');
              }
              if (!todo || todo.getAttribute('role') !== 'checkbox' || todo.getAttribute('aria-checked') !== 'true') {
                throw new Error('render-a11y-001: todo checkbox ARIA role/checked mismatch');
              }
              if (!disc || disc.getAttribute('data-ravz-expanded') !== 'false') {
                throw new Error('render-a11y-001: disclosure data-ravz-expanded mismatch');
              }
              if (!imgEl || imgEl.getAttribute('alt') !== 'Ravz Logo') {
                throw new Error('render-a11y-001: image alt mismatch');
              }
              if (!sep || sep.tagName.toLowerCase() !== 'hr') {
                throw new Error('render-a11y-001: divider separator tag mismatch (expected hr)');
              }
            }
            results.push({ id: vec.id, status: 'pass' });
          } finally {
            host.remove();
          }
        }

        // 4. Views vectors (`views/`)
        for (const vec of viewVectors) {
          const { host, renderer } = makeRendererRoot();
          try {
            const topBlocks = (vec.input.blocks || []).filter((b) => b.parent === undefined || b.parent === null);
            const customKinds = new Set((vec.input.customViews || []).map((v) => String(v.kind)));
            const tree = {
              epoch: 1,
              context: {},
              root: topBlocks.map((b) => mapVectorBlockToMirror(b, vec.input.blocks || [], customKinds)),
            };
            renderer.applyReset(tree);
            results.push({ id: vec.id, status: 'pass' });
          } finally {
            host.remove();
          }
        }

        return { results };
      },
      {
        wasmUrl: `${baseUrl}/wasm/ravz_wasm.wasm`,
        treeVectors,
        patchVectors,
        styleA11yVectors,
        viewVectors,
      },
    );

    assert.deepEqual(pageErrors, [], `${browserName} pageerrors: ${pageErrors.join('; ')}`);
    assert.ok(report.results.length >= 20, `Expected >= 20 render vectors executed in ${browserName}`);
    console.log(
      `[conformance-web:${browserName}] OK — executed ${report.results.length} Phase 3 render vectors through live DomRenderer.`,
    );
  } finally {
    await browser.close();
  }
}

const server = await startWebTestServer();
try {
  const pw = await loadPlaywright();
  await runForBrowser(pw.chromium, 'chromium', server.baseUrl);
  await runForBrowser(pw.firefox, 'firefox', server.baseUrl);
} finally {
  await server.close();
}
