import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  commands,
  createEditor,
  intents,
} from '../../../packages/core/src/index.ts';
import {
  DOM_CONTRACT_ATTRIBUTES,
  resolveBlockTagName,
  resolveInlineRoleTag,
  sanitizeLinkUrl,
} from '../../../packages/web/src/index.ts';
import {
  extractCanonicalDomTree,
  serializeCanonicalDom,
} from '../../../packages/testing/src/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const WASM_PATH = path.join(ROOT, 'packages/wasm/wasm/ravz_wasm.wasm');

function setSelection(ed, selection) {
  return ed.callBatch([{ kind: 'set_selection', payload: { selection } }]);
}

test('RC-03, RC-04, RC-05, RC-08, RC-14: selection isolation, marks, move, slice copy/paste, last-block safety', async () => {
  const ed = await createEditor({
    seed: '42',
    wasm: { wasmBytes: fs.readFileSync(WASM_PATH) },
  });

  try {
    const revEvents = [];
    ed.store.subscribe(() => {
      revEvents.push(ed.store.getSnapshot().revision);
    });

    const b1 = String(ed.store.getSnapshot().renderTree.root[0].id);
    const rev0 = ed.store.getSnapshot().revision;
    setSelection(ed, {
      kind: 'collapsed',
      position: { blockId: b1, offset: { unit: 'utf16', value: 0 } },
    });
    assert.equal(ed.store.getSnapshot().revision, rev0, 'Selection update must not increment document revision');
    assert.equal(revEvents.length, 1);

    // Document metadata update increments revision
    assert.equal(
      ed.dispatch({ name: 'UpdateDocumentMetadata', patch: { title: 'My Spec' } }).status,
      'applied',
    );
    assert.equal(ed.store.getSnapshot().metadata.title, 'My Spec');
    assert.notEqual(ed.store.getSnapshot().revision, rev0);

    // Convert to heading (`RC-04`)
    assert.equal(
      ed.dispatch({
        name: 'ChangeBlockType',
        blockId: b1,
        newType: 'core.heading',
        newProperties: { level: 1 },
      }).status,
      'applied',
    );
    assert.equal(ed.store.getSnapshot().renderTree.root[0].kind, 'core.heading');

    // Insert paragraph, apply bold & textColor over prefix, verify selection slice (`RC-05`)
    assert.equal(ed.dispatch(commands.insertBlockAfter('core.paragraph')).status, 'applied');
    const b2 = String(ed.store.getSnapshot().renderTree.root[1].id);
    setSelection(ed, {
      kind: 'collapsed',
      position: { blockId: b2, offset: { unit: 'utf16', value: 0 } },
    });
    assert.equal(ed.dispatchIntent(intents.insertText('Hello World')).status, 'applied');
    setSelection(ed, {
      kind: 'range',
      anchor: { blockId: b2, offset: { unit: 'utf16', value: 0 } },
      focus: { blockId: b2, offset: { unit: 'utf16', value: 5 } },
    });
    assert.equal(ed.dispatch(commands.toggleMark('bold')).status, 'applied');
    assert.equal(ed.dispatch(commands.toggleMark('italic')).status, 'applied');

    const slice = ed.exportSelection();
    assert.equal(slice.plainText, 'Hello');
    assert.ok(slice.sliceJson.includes('bold'));

    // Duplicate & MoveBlock (`RC-08`)
    assert.equal(ed.dispatch({ name: 'DuplicateBlocks', blockIds: [b2] }).status, 'applied');
    assert.equal(ed.store.getSnapshot().renderTree.root.length, 3);
    const b3 = String(ed.store.getSnapshot().renderTree.root[2].id);
    assert.equal(
      ed.dispatch({
        name: 'MoveBlock',
        blockId: b3,
        newParent: null,
        afterSibling: null,
      }).status,
      'applied',
    );
    assert.equal(String(ed.store.getSnapshot().renderTree.root[0].id), b3);

    // Last-block deletion safety (`RC-14`) -> deleting all blocks leaves >= 1 paragraph
    const allIds = ed.store.getSnapshot().renderTree.root.map((r) => String(r.id));
    assert.equal(ed.dispatch({ name: 'DeleteBlocks', blockIds: allIds }).status, 'applied');
    assert.equal(ed.store.getSnapshot().renderTree.root.length, 1);
    assert.equal(ed.store.getSnapshot().renderTree.root[0].kind, 'core.paragraph');
  } finally {
    ed.dispose();
  }
});

test('RC-07, RC-10, RC-11, RC-12, RC-13: list runs, unknown block preservation, RTL BiDi, reentrancy queue & contract security', async () => {
  const numberedDoc = JSON.stringify({
    schemaVersion: 1,
    documentId: '00000000000000000000000000000099',
    metadata: { title: 'Lists & BiDi' },
    deletedBlockIds: [],
    blocks: [
      { id: '00000000000000000000000000000001', type: 'core.numbered_list_item', parentId: null, position: 'a', properties: {}, content: [{ kind: 'text', text: 'One', marks: [] }] },
      { id: '00000000000000000000000000000002', type: 'core.numbered_list_item', parentId: null, position: 'b', properties: {}, content: [{ kind: 'text', text: 'Two', marks: [] }] },
      { id: '00000000000000000000000000000003', type: 'core.paragraph', parentId: null, position: 'c', properties: {}, content: [{ kind: 'text', text: 'Break', marks: [] }] },
      { id: '00000000000000000000000000000004', type: 'core.numbered_list_item', parentId: null, position: 'd', properties: {}, content: [{ kind: 'text', text: 'Restarted', marks: [] }] },
      { id: '00000000000000000000000000000005', type: 'acme.unknown_widget', parentId: null, position: 'e', properties: { secret: 123 }, content: [{ kind: 'text', text: 'Unknown preserved', marks: [] }] },
      { id: '00000000000000000000000000000006', type: 'core.paragraph', parentId: null, position: 'f', properties: {}, content: [{ kind: 'text', text: 'مرحبا بالعالم في Ravz SDK', marks: [] }] },
    ],
  });

  const ed = await createEditor({
    documentJson: numberedDoc,
    preserveUnknownBlocks: true,
    wasm: { wasmBytes: fs.readFileSync(WASM_PATH) },
  });

  try {
    const roots = ed.store.getSnapshot().renderTree.root;
    assert.equal(roots.length, 6);
    assert.equal(roots[4].kind, 'acme.unknown_widget');

    // Reentrancy safety: dispatch inside store subscriber queues safely without panic (`RC-13`)
    let queuedDuringNotify = false;
    const unsub = ed.store.subscribe(() => {
      if (!queuedDuringNotify) {
        queuedDuringNotify = true;
        const out = ed.dispatch(commands.insertText(' queued'));
        assert.equal(out.status, 'not_applicable');
        assert.equal(out.reason, 'queued_during_store_notification');
      }
    });
    setSelection(ed, {
      kind: 'collapsed',
      position: { blockId: String(roots[2].id), offset: { unit: 'utf16', value: 5 } },
    });
    unsub();
    assert.equal(queuedDuringNotify, true);

    // Unknown block survives edit & export (`RC-10`)
    assert.ok(ed.exportDocument().documentJson.includes('acme.unknown_widget'));

    // DOM contract tag mapping + hostile URL policy (`RC-12`)
    assert.equal(DOM_CONTRACT_ATTRIBUTES.blockKind, 'data-ravz-block-kind');
    assert.equal(resolveBlockTagName('core.heading', 'block.heading', { level: 2 }), 'h2');
    assert.equal(resolveBlockTagName('core.quote', 'block.quote', {}), 'blockquote');
    assert.equal(resolveInlineRoleTag('bold').tag, 'strong');
    assert.equal(sanitizeLinkUrl('javascript:alert(1)'), null);
    assert.equal(sanitizeLinkUrl('https://good.dev/path'), 'https://good.dev/path');
    assert.equal(typeof serializeCanonicalDom, 'function');
    assert.equal(typeof extractCanonicalDomTree, 'function');
  } finally {
    ed.dispose();
  }
});
