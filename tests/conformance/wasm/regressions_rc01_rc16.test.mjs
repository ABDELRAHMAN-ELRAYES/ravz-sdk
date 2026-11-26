import test from 'node:test';
import assert from 'node:assert/strict';

import { createEditor } from '../../../packages/react/src/public/createEditor.ts';
import { RavzSdkError } from '../../../packages/react/src/types/wire.ts';
import { initRavzWasm } from '../../../packages/react/src/wasm/WasmBridge.ts';
import { getInternalEditorAccess } from '../../../packages/react/src/public/internalAccess.ts';
import { sanitizeHtmlToSlice, serializeSliceToHtml } from '../../../packages/react/src/adapter/ClipboardSanitizer.ts';
import { computeWritingDirection } from '../../../packages/react/src/adapter/SelectionCoordinator.ts';
import { computeNumberedRunIndices } from '../../../packages/react/src/render/numberedRuns.ts';

test('RC-03, RC-04, RC-05, RC-08, RC-09, RC-14: structural commands, colors, partialMarks, slash execution & last-block safety', async () => {
  await initRavzWasm();
  const ed = createEditor({ seed: 42 });
  try {
    const txEvents = [];
    const docEvents = [];
    ed.subscribe((ev) => txEvents.push(ev));
    ed.subscribeDocumentChange((ev) => docEvents.push(ev));

    // Selection update must NOT increment revision or fire onDocumentChange
    const b1 = ed.getRootIds()[0];
    const rev0 = ed.getRevision();
    ed.setSelection({ kind: 'collapsed', blockId: b1, offsetUtf16: 0 });
    assert.equal(ed.getRevision(), rev0);
    assert.equal(docEvents.length, 0);
    assert.equal(txEvents.length, 1);
    assert.equal(txEvents[0].docChanged, false);

    // Document metadata update increments revision & fires onDocumentChange
    ed.dispatchCommand({ type: 'UpdateDocumentMetadata', patch: { title: 'My Spec' } });
    assert.equal(ed.getDocumentMetadata().title, 'My Spec');
    assert.equal(docEvents.length, 1);

    // Slash command on `/head` converts cleanly in place with 0 orphan paragraphs (`RC-04`)
    ed.dispatchIntent({ type: 'InsertText', text: '/head' });
    ed.dispatchCommand({
      type: 'ExecuteSlashCommand',
      blockId: b1,
      slashStartUtf16: 0,
      slashEndUtf16: 5,
      blockType: 'core.heading',
      properties: { level: 1 },
    });
    assert.equal(ed.getRootIds().length, 1);
    assert.equal(ed.getBlock(b1).blockType, 'core.heading');
    assert.equal(ed.getBlock(b1).plainText, '');

    // Insert paragraph, test partialMarks & ApplyMark(textColor, highlight) (`RC-05`)
    ed.dispatchCommand({ type: 'InsertBlockAfter', targetBlockId: b1, blockType: 'core.paragraph' });
    const b2 = ed.getRootIds()[1];
    ed.dispatchIntent({ type: 'InsertText', text: 'Hello World' });
    ed.setSelection({
      kind: 'textRange',
      anchor: { blockId: b2, offsetUtf16: 0 },
      focus: { blockId: b2, offsetUtf16: 5 },
    });
    ed.dispatchCommand({ type: 'ToggleMark', mark: 'bold' });
    ed.dispatchCommand({ type: 'ApplyMark', mark: { type: 'textColor', color: 'blue' } });
    // Expand selection across bold + plain -> bold is in partialMarks, not activeMarks
    ed.setSelection({
      kind: 'textRange',
      anchor: { blockId: b2, offsetUtf16: 0 },
      focus: { blockId: b2, offsetUtf16: 11 },
    });
    const toolbar = ed.getToolbarState();
    assert.equal(toolbar.activeMarks.some((m) => m.type === 'bold'), false);
    assert.equal(toolbar.partialMarks?.some((m) => m.type === 'bold'), true);
    assert.equal(toolbar.partialMarks?.some((m) => m.type === 'textColor'), true);

    // Duplicate & MoveBlocks multi-select (`RC-08`)
    ed.dispatchCommand({ type: 'DuplicateBlocks', blockIds: [b2] });
    assert.equal(ed.getRootIds().length, 3);
    const b3 = ed.getRootIds()[2];
    ed.dispatchCommand({
      type: 'MoveBlocks',
      blockIds: [b2, b3],
      newParent: null,
      afterSibling: null,
    });
    assert.deepEqual(ed.getRootIds(), [b2, b3, b1]);

    // Last-block deletion safety (`RC-14`) -> deleting ALL blocks leaves 1 clean paragraph
    ed.dispatchCommand({ type: 'DeleteBlocks', blockIds: [b2, b3, b1] });
    assert.equal(ed.getRootIds().length, 1);
    assert.equal(ed.getBlock(ed.getRootIds()[0]).blockType, 'core.paragraph');
  } finally {
    ed.destroy();
  }
});

test('RC-07, RC-10, RC-11, RC-12, RC-13, RC-16: contiguous numbering, unknown preservation, BiDi, XSS sanitization & reentrancy', async () => {
  await initRavzWasm();

  // Contiguous numbered run reset across non-numbered siblings (`RC-07`)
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

  let caughtReentrant = null;
  const ed = createEditor({
    initialDocumentJson: numberedDoc,
    onTransaction() {
      try {
        ed.dispatchIntent({ type: 'InsertText', text: 'illegal-reentry' });
      } catch (err) {
        caughtReentrant = err;
      }
    },
  });

  try {
    const { store, geometry } = getInternalEditorAccess(ed);
    const runs = computeNumberedRunIndices(store, ed.getRootIds());
    assert.equal(runs.get('00000000000000000000000000000001'), 1);
    assert.equal(runs.get('00000000000000000000000000000002'), 2);
    assert.equal(runs.get('00000000000000000000000000000004'), 1);

    // BiDi RTL direction detection (`RC-11`)
    assert.equal(
      computeWritingDirection(ed.getBlock('00000000000000000000000000000006').plainText),
      'rtl',
    );

    // Reentrancy guard triggered cleanly on mutation (`RC-13`)
    ed.setSelection({ kind: 'collapsed', blockId: '00000000000000000000000000000003', offsetUtf16: 0 });
    assert.ok(caughtReentrant instanceof RavzSdkError && caughtReentrant.code === 'API-REENTRANT-DISPATCH');

    // Geometry pruning when block is deleted (`RC-16`)
    geometry.recordLayout('00000000000000000000000000000003', { x: 0, y: 100, width: 600, height: 32 });
    geometry.flushNow();
    assert.ok(geometry.getRect('00000000000000000000000000000003'));
    ed.dispatchCommand({ type: 'DeleteBlocks', blockIds: ['00000000000000000000000000000003'] });
    assert.equal(geometry.getRect('00000000000000000000000000000003'), undefined);

    // Unknown block still preserved on export (`RC-10`)
    assert.ok(ed.exportSerialized().includes('acme.unknown_widget'));
  } finally {
    ed.destroy();
  }

  // Hostile HTML sanitization strips scripts, handlers, and javascript: links (`RC-12`)
  const hostile = `<p>Safe <b>bold</b><script>alert(1)</script><img src=x onerror=alert(2)><a href="javascript:evil()">bad</a><a href="https://good.dev">ok</a></p>`;
  const slice = sanitizeHtmlToSlice(hostile);
  assert.ok(slice);
  assert.equal(slice.nodes.length, 1);
  const plain = slice.nodes[0].content.map((s) => (s.kind === 'text' ? s.text : '')).join('');
  assert.equal(plain.includes('alert(1)'), false);
  assert.equal(plain.includes('bad'), true);
  assert.equal(
    slice.nodes[0].content.some((s) => s.kind === 'text' && s.marks.some((m) => m.type === 'link' && m.href.startsWith('javascript:'))),
    false,
  );
  assert.equal(
    slice.nodes[0].content.some((s) => s.kind === 'text' && s.marks.some((m) => m.type === 'link' && m.href === 'https://good.dev')),
    true,
  );

  // Clean HTML serialization round-trip
  const outHtml = serializeSliceToHtml(slice);
  assert.ok(outHtml.includes('<strong>bold</strong>'));
  assert.ok(outHtml.includes('href="https://good.dev"'));
});
