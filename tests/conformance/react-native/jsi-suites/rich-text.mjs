import assert from 'node:assert/strict';

import { createEditor } from '../../../../packages/react-native/src/public/createEditor.ts';
import { RavzSdkError } from '../../../../packages/react-native/src/types/wire.ts';
import { nativeHost, readJson } from './helpers.mjs';

export function runRichTextUnicodeViaFfi() {
  const data = readJson('contracts/vectors/doc/richtext-unicode/v1-unicode-and-urls.json');
  let count = 0;

  for (const vec of data.vectors) {
    count += 1;
    if (vec.kind === 'unicode_offsets') {
      const ed = createEditor({ seed: 100 + count, nativeHost });
      try {
        const blockId = ed.getRootIds()[0];
        ed.dispatchIntent({ type: 'InsertText', text: vec.text });
        const snap = ed.getBlock(blockId);
        assert.equal(snap.utf8Len, vec.expectedUtf8Len, `${vec.id}: utf8Len`);
        assert.equal(snap.utf16Len, vec.expectedUtf16Len, `${vec.id}: utf16Len`);

        for (const pair of vec.offsetPairs || []) {
          ed.setSelection({ kind: 'collapsed', blockId, offsetUtf16: pair.utf16 });
          assert.equal(ed.getSelection().offsetUtf8, pair.utf8, `${vec.id}: utf16->utf8`);
        }
        for (const bad16 of vec.invalidUtf16Offsets || []) {
          assert.throws(
            () => ed.setSelection({ kind: 'collapsed', blockId, offsetUtf16: bad16 }),
            (err) => err instanceof RavzSdkError && err.code === 'TXT-INVALID-UTF16-OFFSET',
            `${vec.id}: invalid utf16 ${bad16}`,
          );
        }
        for (const bad8 of vec.invalidUtf8Offsets || []) {
          assert.throws(
            () => ed.setSelection({ kind: 'collapsed', blockId, offsetUtf8: bad8 }),
            (err) => err instanceof RavzSdkError && ['TXT-INVALID-UTF8-BOUNDARY', 'SEL-INVALID-OFFSET'].includes(err.code),
            `${vec.id}: invalid utf8 ${bad8}`,
          );
        }
      } finally {
        ed.destroy();
      }
    } else if (vec.kind === 'url_safety') {
      const ed = createEditor({ seed: 200 + count, nativeHost });
      try {
        const blockId = ed.getRootIds()[0];
        ed.dispatchIntent({ type: 'InsertText', text: 'linktext' });
        ed.setSelection({
          kind: 'textRange',
          anchor: { blockId, offsetUtf16: 0 },
          focus: { blockId, offsetUtf16: 8 },
        });
        if (vec.valid) {
          ed.dispatchCommand({ type: 'ApplyLink', href: vec.url, title: null });
          const runs = ed.getBlock(blockId).runs;
          assert.equal(runs[0].marks[0].href, vec.expectedNormalized, `${vec.id}: normalized url`);
        } else {
          assert.throws(
            () => ed.dispatchCommand({ type: 'ApplyLink', href: vec.url, title: null }),
            (err) => err instanceof RavzSdkError && err.code === vec.expectedError,
            `${vec.id}: unsafe url`,
          );
        }
      } finally {
        ed.destroy();
      }
    } else if (vec.kind === 'normalization') {
      const ed = createEditor({ seed: 300 + count, nativeHost });
      try {
        const blockId = ed.getRootIds()[0];
        const content = vec.inputSegments.map((seg) => ({
          kind: 'text',
          text: seg.text,
          marks: seg.marks.map((mk) => ({ type: mk })),
        }));
        ed.dispatchIntent({
          type: 'PasteSlice',
          slice: {
            nodes: [
              {
                blockType: 'core.paragraph',
                properties: {},
                content,
                children: [],
              },
            ],
          },
        });
        const blk = ed.getBlock(blockId);
        assert.equal(blk.plainText, vec.expectedPlainText, `${vec.id}: plainText`);
        assert.equal(blk.runs.length, vec.expectedSegmentCount, `${vec.id}: merged runs`);
      } finally {
        ed.destroy();
      }
    }
  }
  return count;
}
