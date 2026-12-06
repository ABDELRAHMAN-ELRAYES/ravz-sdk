import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { createEditor, isRavzError } from '../../../packages/core/src/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');

test('Hostile extension corpus: all 14 hostile cases rejected with exact EXT-*/LIM-EXT-* codes and zero pollution (§19.2)', async () => {
  const corpus = JSON.parse(
    fs.readFileSync(
      path.join(ROOT, 'tests/security/hostile-inputs/extension-corpus.json'),
      'utf8',
    ),
  );
  assert.equal(corpus.cases.length, 14);

  for (const c of corpus.cases) {
    let extensions;
    if (c.kind === 'raw_manifest_json') {
      extensions = [c.rawJson];
    } else if (c.kind === 'oversized_manifest') {
      const pad = 'a'.repeat(c.padBytes);
      extensions = [
        JSON.stringify({
          id: 'acme.big',
          version: '1.0.0',
          ravzApi: '^1.0',
          capabilities: [],
          metadata: { displayName: pad },
        }),
      ];
    } else if (c.kind === 'deep_json') {
      let nested = '1';
      for (let i = 0; i < c.depth; i++) nested = `{"a":${nested}}`;
      extensions = [
        `{"id":"acme.deep","version":"1.0.0","ravzApi":"^1.0","capabilities":[],"extra":${nested}}`,
      ];
    } else if (c.kind === 'multi_manifest') {
      extensions = c.manifests;
    } else {
      throw new Error(`Unknown hostile case kind: ${c.kind}`);
    }

    await assert.rejects(
      () => createEditor({ extensions }),
      (err) => {
        assert.ok(isRavzError(err), `${c.id}: expected RavzError, got ${err}`);
        assert.equal(
          err.code,
          c.expectedCode,
          `${c.id}: expected code ${c.expectedCode}, got ${err.code} (${err.message})`,
        );
        return true;
      },
      `${c.id}: hostile extension must be rejected`,
    );
  }

  assert.equal(({}).polluted, undefined, 'Object.prototype must remain clean');
});
