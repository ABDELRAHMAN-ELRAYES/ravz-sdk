import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');

function readJson(rel) {
  return JSON.parse(fs.readFileSync(path.join(ROOT, rel), 'utf8'));
}

// 1. Validate all 4 Phase 0 meta-schemas use pinned Draft 2020-12 + $id + additionalProperties: false
const META_SCHEMAS = [
  'contracts/schemas/v1/vector.schema.json',
  'contracts/schemas/v1/error-codes.schema.json',
  'contracts/schemas/v1/tokens.schema.json',
  'contracts/schemas/v1/contract-manifest.schema.json',
];
for (const rel of META_SCHEMAS) {
  const s = readJson(rel);
  assert.equal(s.$schema, 'https://json-schema.org/draft/2020-12/schema', `${rel}: pinned draft`);
  assert.ok(typeof s.$id === 'string' && s.$id.startsWith('https://ravz-sdk.dev/'), `${rel}: $id`);
  assert.equal(s.additionalProperties, false, `${rel}: additionalProperties: false`);
  assert.ok(typeof s.description === 'string' && s.description.length > 0, `${rel}: description`);
}

// 2. Validate contracts/manifest.json and referenced paths
const manifest = readJson('contracts/manifest.json');
assert.equal(manifest.contractVersion, 1);
assert.equal(manifest.schemaDialect, 'https://json-schema.org/draft/2020-12/schema');
for (const item of manifest.contracts) {
  assert.ok(fs.existsSync(path.join(ROOT, item.path)), `missing contract path ${item.path}`);
  assert.ok(fs.existsSync(path.join(ROOT, item.schema)), `missing schema path ${item.schema}`);
}
for (const gen of manifest.generators) {
  assert.ok(fs.existsSync(path.join(ROOT, gen.entry)), `missing generator ${gen.entry}`);
}

// 3. Validate contracts/errors/codes.json uniqueness, classes, and non-orphaned replaced_by
const errorReg = readJson('contracts/errors/codes.json');
assert.equal(errorReg.contractVersion, 1);
const codeSet = new Set();
const VALID_CLASSES = new Set(['syntax', 'semantic', 'unsupported', 'limit', 'security', 'internal']);
for (const entry of errorReg.errors) {
  assert.ok(/^[A-Z][A-Z0-9_-]+$/.test(entry.code), `invalid code format: ${entry.code}`);
  assert.ok(!codeSet.has(entry.code), `duplicate error code: ${entry.code}`);
  codeSet.add(entry.code);
  if (entry.class !== undefined) {
    assert.ok(VALID_CLASSES.has(entry.class), `invalid class '${entry.class}' on ${entry.code}`);
  }
}
for (const entry of errorReg.errors) {
  if (entry.replaced_by) {
    assert.ok(codeSet.has(entry.replaced_by), `orphaned replaced_by '${entry.replaced_by}' on ${entry.code}`);
  }
}
for (const seed of ['INTERNAL_PANIC', 'INVALID_ARGUMENT', 'DISPOSED', 'LIMIT_EXCEEDED', 'UNSUPPORTED_VERSION']) {
  assert.ok(codeSet.has(seed), `missing Phase 0 seed code: ${seed}`);
}

// 4. Validate skeleton vectors against vector schema rules & error registry
export function validateVectorObject(vec, registrySet) {
  assert.ok(typeof vec.id === 'string' && /^[a-z]+-[a-z0-9-]+-[0-9]{3}$/.test(vec.id), `invalid id ${vec.id}`);
  assert.equal(typeof vec.contract_version, 'number');
  assert.ok(['skeleton', 'doc', 'editor', 'render', 'ffi', 'extensions'].includes(vec.area), `invalid area ${vec.area}`);
  assert.ok(typeof vec.description === 'string' && vec.description.length > 0, 'missing description');
  assert.ok(Array.isArray(vec.covers), 'covers must be array');
  assert.ok(vec.input && typeof vec.input === 'object', 'input must be object');
  const hasExpected = vec.expected !== undefined;
  const hasErr = vec.expected_error !== undefined;
  assert.ok(hasExpected !== hasErr, `${vec.id}: exactly one of expected or expected_error required`);
  if (hasErr) {
    assert.ok(registrySet.has(vec.expected_error), `${vec.id}: unregistered expected_error ${vec.expected_error}`);
  }
  for (const code of vec.covers) {
    assert.ok(registrySet.has(code), `${vec.id}: unregistered covers code ${code}`);
  }
}

// Negative fixture proof: malformed vector & unregistered error code MUST fail
assert.throws(
  () => validateVectorObject({ id: 'BAD', contract_version: 1, area: 'skeleton', description: 'x', covers: [], input: {}, expected: {} }, codeSet),
  /invalid id/,
);
assert.throws(
  () => validateVectorObject({ id: 'skeleton-neg-001', contract_version: 1, area: 'skeleton', description: 'x', covers: [], input: {}, expected_error: 'UNREGISTERED_CODE' }, codeSet),
  /unregistered expected_error/,
);

const skelDir = path.join(ROOT, 'contracts/vectors/skeleton');
if (fs.existsSync(skelDir)) {
  const files = fs.readdirSync(skelDir).filter((f) => f.endsWith('.json')).sort();
  const seenIds = new Set();
  for (const f of files) {
    const vec = readJson(path.join('contracts/vectors/skeleton', f));
    validateVectorObject(vec, codeSet);
    assert.ok(!seenIds.has(vec.id), `duplicate vector id ${vec.id}`);
    seenIds.add(vec.id);
  }
  console.log(`[verify-contracts] OK — ${META_SCHEMAS.length} meta-schemas, ${codeSet.size} error codes, manifest, and ${files.length} skeleton vectors validated (negative tests passed).`);
} else {
  console.log(`[verify-contracts] OK — ${META_SCHEMAS.length} meta-schemas, ${codeSet.size} error codes, and manifest validated.`);
}
