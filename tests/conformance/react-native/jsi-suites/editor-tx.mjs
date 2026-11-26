import assert from 'node:assert/strict';

import { createEditor } from '../../../../packages/react-native/src/public/createEditor.ts';
import { getInternalEditorAccess } from '../../../../packages/react-native/src/public/internalAccess.ts';
import { RavzSdkError } from '../../../../packages/react-native/src/types/wire.ts';
import { getPreorderIds, nativeHost, readJson } from './helpers.mjs';

export function runEditorTransactionsViaFfi() {
  const data = readJson('contracts/vectors/editor/transactions/v1-editor-transactions.json');
  let count = 0;

  for (const vec of data.vectors) {
    count += 1;
    const ed = createEditor({ emptyDocument: true, seed: 77, manualClockMs: 1000, nativeHost });
    const ordinalToId = new Map();
    let nextOrdinal = 1;
    const recordInserted = (cs) => {
      for (const id of cs.insertedBlocks) {
        if (!Array.from(ordinalToId.values()).includes(id)) {
          ordinalToId.set(nextOrdinal, id);
          nextOrdinal += 1;
        }
      }
    };

    try {
      for (let i = 0; i < vec.steps.length; i++) {
        const s = vec.steps[i];
        const exec = () => {
          switch (s.action) {
            case 'insert_block': {
              const cs = ed.dispatchCommand({ type: 'InsertBlockAfter', blockType: s.blockType });
              recordInserted(cs);
              break;
            }
            case 'insert_text':
              ed.dispatchIntent({ type: 'InsertText', text: s.text });
              break;
            case 'set_cursor': {
              const bid = ordinalToId.get(s.block);
              ed.setSelection({ kind: 'collapsed', blockId: bid, offsetUtf8: s.offset });
              break;
            }
            case 'select_range': {
              const ab = ordinalToId.get(s.anchorBlock);
              const fb = ordinalToId.get(s.focusBlock);
              ed.setSelection({
                kind: 'textRange',
                anchor: { blockId: ab, offsetUtf8: s.anchorOffset },
                focus: { blockId: fb, offsetUtf8: s.focusOffset },
              });
              break;
            }
            case 'split': {
              const cs = ed.dispatchCommand({ type: 'SplitBlockAtSelection' });
              recordInserted(cs);
              break;
            }
            case 'backspace':
              ed.dispatchCommand({ type: 'DeleteBackward' });
              break;
            case 'indent':
              ed.dispatchCommand({ type: 'IndentBlock', blockId: ordinalToId.get(s.block) });
              break;
            case 'toggle_mark':
              ed.dispatchCommand({ type: 'ToggleMark', mark: s.mark });
              break;
            case 'undo':
              ed.undo();
              break;
            case 'redo':
              ed.redo();
              break;
            case 'set_mode':
              ed.setMode(s.mode === 'readonly' ? 'readOnly' : 'editable');
              break;
            default:
              throw new Error(`Unsupported conformance action ${s.action}`);
          }
        };

        if (s.expectError) {
          assert.throws(
            exec,
            (err) => err instanceof RavzSdkError && err.code === s.expectError,
            `${vec.id} step ${i}: expected ${s.expectError}`,
          );
        } else {
          exec();
        }
      }

      if (vec.expectedBlocks) {
        const preorder = getPreorderIds(getInternalEditorAccess(ed).store);
        assert.equal(preorder.length, vec.expectedBlocks.length, `${vec.id}: block count`);
        vec.expectedBlocks.forEach((eb, idx) => {
          const id = ordinalToId.get(eb.id);
          assert.equal(preorder[idx], id, `${vec.id}: order at ${idx}`);
          const snap = ed.getBlock(id);
          assert.equal(snap.blockType, eb.type, `${vec.id}: blockType`);
          assert.equal(snap.plainText, eb.text, `${vec.id}: plainText`);
          const expParent = eb.parent === null ? 'root' : ordinalToId.get(eb.parent);
          assert.equal(snap.parentId, expParent, `${vec.id}: parentId`);
        });
      }

      if (vec.expectedPlainTexts) {
        for (const item of vec.expectedPlainTexts) {
          const snap = ed.getBlock(ordinalToId.get(item.id));
          assert.equal(snap.plainText, item.text, `${vec.id}: expectedPlainText`);
        }
      }
    } finally {
      ed.destroy();
    }
  }
  return count;
}
