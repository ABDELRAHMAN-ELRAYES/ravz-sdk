import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = path.resolve(__dirname, '../../../..');
const NAPI_PATH = path.join(ROOT, 'target/host-napi/ravz_napi.node');
const require = createRequire(import.meta.url);

export const nativeHost = require(NAPI_PATH);

export function readJson(relPath) {
  return JSON.parse(fs.readFileSync(path.join(ROOT, relPath), 'utf8'));
}

export function getPreorderIds(store) {
  const out = [];
  function walk(parentKey) {
    for (const id of store.getChildIds(parentKey)) {
      out.push(id);
      walk(id);
    }
  }
  walk('root');
  return out;
}
