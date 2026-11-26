import assert from 'node:assert/strict';

import { createEditor } from '../../../../packages/react-native/src/public/createEditor.ts';
import { RavzSdkError } from '../../../../packages/react-native/src/types/wire.ts';
import { nativeHost, readJson } from './helpers.mjs';

export function runExtensionsViaFfi() {
  const data = readJson('contracts/vectors/editor/extensions/v1-declarative-extensions.json');
  let count = 0;
  for (const vec of data.vectors) {
    count += 1;
    if (vec.expectedOutcome.status === 'error') {
      assert.throws(
        () => {
          const ed = createEditor({
            seed: 400 + count,
            extensions: vec.manifest,
            nativeHost,
          });
          try {
            for (const step of vec.steps || []) {
              ed.dispatchCommand(step);
            }
          } finally {
            ed.destroy();
          }
        },
        (err) => err instanceof RavzSdkError && err.code === vec.expectedOutcome.errorCode,
        `${vec.id}: expected ${vec.expectedOutcome.errorCode}`,
      );
    } else if (vec.document) {
      const ed = createEditor({
        seed: 400 + count,
        strictSchema: vec.unknownBlockPolicy === 'reject',
        initialDocumentJson: JSON.stringify(vec.document),
        nativeHost,
      });
      try {
        const blocks = ed.getSnapshot().blocks;
        assert.ok(
          blocks.some((b) => b.blockType === vec.expectedOutcome.preservedBlockType),
          `${vec.id}: expected preserved block`,
        );
      } finally {
        ed.destroy();
      }
    } else {
      const ed = createEditor({
        seed: 400 + count,
        extensions: vec.manifest,
        nativeHost,
      });
      try {
        for (const step of vec.steps || []) {
          if (step.type === 'Undo') {
            ed.undo();
          } else if (step.type === 'Redo') {
            ed.redo();
          } else {
            ed.dispatchCommand(step);
          }
        }
        const blocks = ed.getSnapshot().blocks;
        assert.ok(
          blocks.some((b) => b.blockType === vec.expectedOutcome.expectedCustomBlockType),
          `${vec.id}: expected custom block`,
        );
        assert.equal(blocks[0].utf16Len, vec.expectedOutcome.expectedInlineUtf16Len, `${vec.id}: utf16Len`);
      } finally {
        ed.destroy();
      }
    }
  }
  return count;
}
