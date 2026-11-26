import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { createEditor } from '../../../../packages/react-native/src/public/createEditor.ts';
import { getInternalEditorAccess } from '../../../../packages/react-native/src/public/internalAccess.ts';
import { RavzSdkError } from '../../../../packages/react-native/src/types/wire.ts';
import { ROOT, nativeHost, readJson } from './helpers.mjs';

export function runSerializationViaFfi() {
  const data = readJson('contracts/vectors/doc/serialization/v1-codec-and-adversarial.json');
  let count = 0;

  for (const vec of data.vectors) {
    count += 1;
    if (vec.limits) continue; // Custom CodecLimits overrides are Rust-internal; default limits apply across FFI

    const ed = createEditor({ emptyDocument: true, strictSchema: true, nativeHost });
    try {
      if (vec.expectError) {
        assert.throws(
          () => ed.loadSerialized(vec.rawJson),
          (err) => err instanceof RavzSdkError && err.code === vec.expectError,
          `${vec.id}: expected ${vec.expectError}`,
        );
      } else {
        ed.loadSerialized(vec.rawJson);
        const exp1 = ed.exportSerialized();
        ed.loadSerialized(exp1);
        const exp2 = ed.exportSerialized();
        assert.equal(exp1, exp2, `${vec.id}: canonical idempotent JSON roundtrip`);
      }
    } finally {
      ed.destroy();
    }
  }
  return count;
}

export function runMultilingualFixtureRoundtrip() {
  const raw = fs.readFileSync(path.join(ROOT, 'tests/perf/corpus/multilingual-sample.json'), 'utf8');
  const ed = createEditor({ emptyDocument: true, nativeHost });
  try {
    ed.loadSerialized(raw);
    assert.ok(getInternalEditorAccess(ed).store.getAllBlockCount() > 0);
    const exported = ed.exportSerialized();
    ed.loadSerialized(exported);
    assert.equal(ed.exportSerialized(), exported);
  } finally {
    ed.destroy();
  }
  return 1;
}
