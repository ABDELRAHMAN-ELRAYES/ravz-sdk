import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');

function readJson(rel) {
  return JSON.parse(fs.readFileSync(path.join(ROOT, rel), 'utf8'));
}

function walkJsonFiles(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walkJsonFiles(full, out);
    } else if (entry.name.endsWith('.json')) {
      out.push(full);
    }
  }
  return out.sort();
}

// Minimal Draft 2020-12 structural validator for contract schemas & positive/negative fixtures
export function validateAgainstSchema(val, schema, rootSchema = schema, ctx = '$') {
  if (schema.$ref) {
    assert.ok(schema.$ref.startsWith('#/$defs/'), `${ctx}: unsupported $ref ${schema.$ref}`);
    const defName = schema.$ref.slice('#/$defs/'.length);
    const target = rootSchema.$defs && rootSchema.$defs[defName];
    assert.ok(target, `${ctx}: missing $defs.${defName}`);
    return validateAgainstSchema(val, target, rootSchema, ctx);
  }

  if (schema.type !== undefined) {
    const allowedTypes = Array.isArray(schema.type) ? schema.type : [schema.type];
    const actualType =
      val === null
        ? 'null'
        : Array.isArray(val)
          ? 'array'
          : Number.isInteger(val)
            ? 'integer'
            : typeof val;
    const matched = allowedTypes.some((t) => t === actualType || (t === 'number' && actualType === 'integer'));
    assert.ok(matched, `${ctx}: expected type ${allowedTypes.join('|')}, got ${actualType}`);
  }

  if (schema.const !== undefined) {
    assert.equal(val, schema.const, `${ctx}: expected const ${schema.const}`);
  }
  if (schema.enum !== undefined) {
    assert.ok(schema.enum.includes(val), `${ctx}: value ${JSON.stringify(val)} not in enum`);
  }

  if (typeof val === 'string') {
    if (schema.minLength !== undefined) assert.ok(val.length >= schema.minLength, `${ctx}: string below minLength`);
    if (schema.maxLength !== undefined) assert.ok(val.length <= schema.maxLength, `${ctx}: string above maxLength`);
    if (schema.pattern !== undefined) assert.ok(new RegExp(schema.pattern).test(val), `${ctx}: pattern mismatch`);
  }

  if (typeof val === 'number') {
    if (schema.minimum !== undefined) assert.ok(val >= schema.minimum, `${ctx}: number below minimum`);
  }

  if (Array.isArray(val)) {
    if (schema.minItems !== undefined) assert.ok(val.length >= schema.minItems, `${ctx}: array below minItems`);
    if (schema.items) {
      for (let i = 0; i < val.length; i++) {
        validateAgainstSchema(val[i], schema.items, rootSchema, `${ctx}[${i}]`);
      }
    }
  } else if (val && typeof val === 'object') {
    if (Array.isArray(schema.required)) {
      for (const reqKey of schema.required) {
        assert.ok(Object.prototype.hasOwnProperty.call(val, reqKey), `${ctx}: missing required '${reqKey}'`);
      }
    }
    if (schema.additionalProperties === false && schema.properties) {
      for (const k of Object.keys(val)) {
        assert.ok(Object.prototype.hasOwnProperty.call(schema.properties, k), `${ctx}: additional property '${k}' forbidden`);
      }
    }
    if (schema.properties) {
      for (const [k, propSchema] of Object.entries(schema.properties)) {
        if (Object.prototype.hasOwnProperty.call(val, k)) {
          validateAgainstSchema(val[k], propSchema, rootSchema, `${ctx}.${k}`);
        }
      }
    }
  }
}

function assertStrictObjectProperties(node, ctx) {
  if (!node || typeof node !== 'object') return;
  if (Array.isArray(node)) {
    for (let i = 0; i < node.length; i++) assertStrictObjectProperties(node[i], `${ctx}[${i}]`);
    return;
  }
  if (node.type === 'object' && node.properties !== undefined && node.additionalProperties !== false) {
    throw new Error(`${ctx}: object schema with properties must set additionalProperties: false`);
  }
  for (const [k, v] of Object.entries(node)) {
    if (k !== 'const' && k !== 'enum') assertStrictObjectProperties(v, `${ctx}.${k}`);
  }
}

// 1. Validate all Phase 0 meta-schemas and Phase 3 render schemas use pinned Draft 2020-12 + $id + additionalProperties: false
const META_SCHEMAS = [
  'contracts/schemas/v1/vector.schema.json',
  'contracts/schemas/v1/error-codes.schema.json',
  'contracts/schemas/v1/tokens.schema.json',
  'contracts/schemas/v1/contract-manifest.schema.json',
];
const RENDER_SCHEMAS = [
  'contracts/schemas/v1/render/style-roles.schema.json',
  'contracts/schemas/v1/render/a11y-semantics.schema.json',
  'contracts/schemas/v1/render/render-tree.schema.json',
  'contracts/schemas/v1/render/patch.schema.json',
  'contracts/schemas/v1/render/update.schema.json',
  'contracts/schemas/v1/render/decoration.schema.json',
  'contracts/schemas/v1/render/selection-view.schema.json',
  'contracts/schemas/v1/render/geometry.schema.json',
  'contracts/schemas/v1/render/projection.schema.json',
];
const BOUNDARY_SCHEMAS = [
  'contracts/schemas/v1/boundary/negotiate.schema.json',
  'contracts/schemas/v1/boundary/config.schema.json',
  'contracts/schemas/v1/boundary/envelope.schema.json',
  'contracts/schemas/v1/boundary/request.schema.json',
  'contracts/schemas/v1/boundary/result.schema.json',
  'contracts/schemas/v1/boundary/event.schema.json',
  'contracts/schemas/v1/boundary/error.schema.json',
];
const EXTENSION_SCHEMAS = [
  'contracts/schemas/v1/extension/extension-manifest.schema.json',
  'contracts/schemas/v1/extension/contributions.schema.json',
  'contracts/schemas/v1/extension/ext-diagnostics.schema.json',
  'contracts/schemas/v1/extension/ext-query.schema.json',
  'contracts/schemas/v1/extension/test-handler-pack.schema.json',
];
const API_GOVERNANCE_SCHEMAS = [
  'contracts/schemas/v1/api/tiers.schema.json',
  'contracts/schemas/v1/api/deprecations.schema.json',
  'contracts/schemas/v1/api/snapshot.schema.json',
];

const loadedSchemas = new Map();
for (const rel of [
  ...META_SCHEMAS,
  ...RENDER_SCHEMAS,
  ...BOUNDARY_SCHEMAS,
  ...EXTENSION_SCHEMAS,
  ...API_GOVERNANCE_SCHEMAS,
]) {
  const s = readJson(rel);
  assert.equal(s.$schema, 'https://json-schema.org/draft/2020-12/schema', `${rel}: pinned draft`);
  assert.ok(typeof s.$id === 'string' && s.$id.startsWith('https://ravz-sdk.dev/'), `${rel}: $id`);
  assert.equal(s.additionalProperties, false, `${rel}: additionalProperties: false`);
  assert.ok(typeof s.description === 'string' && s.description.length > 0, `${rel}: description`);
  assertStrictObjectProperties(s, rel);
  loadedSchemas.set(rel, s);
}

// 2. Validate contracts/manifest.json and referenced paths
const manifest = readJson('contracts/manifest.json');
validateAgainstSchema(manifest, loadedSchemas.get('contracts/schemas/v1/contract-manifest.schema.json'), undefined, 'manifest');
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
for (const seed of [
  'INTERNAL_PANIC',
  'INVALID_ARGUMENT',
  'DISPOSED',
  'LIMIT_EXCEEDED',
  'UNSUPPORTED_VERSION',
  'CANCELLED',
  'RESYNC_REQUIRED',
  'PATCH_INVALID',
  'STALE_GEOMETRY',
  'GEOMETRY_UNAVAILABLE',
  'INTERNAL_RENDER_INVARIANT',
  'EDITOR_FAULTED',
  'REENTRANT_CALL',
  'HOST_CALLBACK_FAILED',
  'BUILD_IDENTITY_MISMATCH',
  'UNSUPPORTED_CAPABILITY',
  'CONCURRENT_ACCESS',
]) {
  assert.ok(codeSet.has(seed), `missing required runtime code: ${seed}`);
}
for (let n = 1; n <= 28; n++) {
  const ren = `REN-${String(n).padStart(3, '0')}`;
  assert.ok(codeSet.has(ren), `missing render invariant code: ${ren}`);
}
for (let n = 1; n <= 20; n++) {
  const bnd = `BND-${String(n).padStart(3, '0')}`;
  assert.ok(codeSet.has(bnd), `missing boundary invariant code: ${bnd}`);
}

// 4. Validate contracts/style/roles.json and contracts/a11y/semantics.json + positive/negative schema checks
const tokensDoc = readJson('contracts/tokens/tokens.json');
const validSemanticTokens = new Set(Object.keys(tokensDoc.semantics || {}));

const styleRolesSchema = loadedSchemas.get('contracts/schemas/v1/render/style-roles.schema.json');
const styleRolesDoc = readJson('contracts/style/roles.json');
validateAgainstSchema(styleRolesDoc, styleRolesSchema, styleRolesSchema, 'roles.json');
const seenRoleKeys = new Set();
for (const r of styleRolesDoc.roles) {
  assert.ok(!seenRoleKeys.has(r.key), `duplicate style role ${r.key}`);
  seenRoleKeys.add(r.key);
  for (const [slot, ref] of Object.entries(r.tokens)) {
    if (ref !== null) {
      assert.ok(validSemanticTokens.has(ref), `style role ${r.key}.${slot} references unknown token '${ref}'`);
    }
  }
}
assert.throws(
  () =>
    validateAgainstSchema(
      {
        contractVersion: 1,
        seedStatus: 'provisional-phase-3-seed',
        roles: [
          {
            key: 'BadKey',
            category: 'block',
            appliesTo: ['core.paragraph'],
            tokens: {
              textColor: 'textPrimary',
              surface: 'surface',
              border: null,
              fontFamily: 'fontFamilySans',
              fontSize: 'bodyFontSize',
              lineHeight: 'bodyLineHeight',
              spacing: 'blockGap',
              radius: null,
            },
            fallbackRole: null,
            nonStyleStateCarrier: 'semantics.role=paragraph',
          },
        ],
      },
      styleRolesSchema,
      styleRolesSchema,
    ),
  /pattern mismatch/,
);

const a11ySchema = loadedSchemas.get('contracts/schemas/v1/render/a11y-semantics.schema.json');
const a11yDoc = readJson('contracts/a11y/semantics.json');
validateAgainstSchema(a11yDoc, a11ySchema, a11ySchema, 'semantics.json');
assert.throws(
  () =>
    validateAgainstSchema(
      {
        ...a11yDoc,
        roles: [
          {
            role: 'paragraph',
            requiredFields: [],
            optionalFields: [],
            allowedStates: [],
            stateCarrier: 'none',
            informativeMappings: { web: 'p', ios: 't', android: 'v' },
          },
        ],
      },
      a11ySchema,
      a11ySchema,
    ),
  /missing required 'flutter'/,
);

// Positive & negative validation for the remaining 7 render schemas
const treeSchema = loadedSchemas.get('contracts/schemas/v1/render/render-tree.schema.json');
const validTreeFixture = {
  epoch: 1,
  context: {
    themeMode: 'high-contrast',
    tokenContractVersion: 1,
    editorMode: 'editable',
    editable: true,
    offsetUnit: 'utf16',
    viewRegistryFingerprint: '0'.repeat(64),
    composition: null,
  },
  root: [
    {
      id: 1,
      kind: 'core.paragraph',
      class: 'text',
      role: 'block.paragraph',
      childrenLayout: 'stack',
      nestingDepth: 1,
      editable: true,
      attrs: {},
      content: { kind: 'rich', runs: [] },
      marker: null,
      table: null,
      tableGrid: null,
      island: null,
      placeholder: null,
      semantics: { role: 'paragraph' },
      children: [],
    },
  ],
};
validateAgainstSchema(validTreeFixture, treeSchema, treeSchema, 'posRenderTree');
assert.throws(
  () => validateAgainstSchema({ ...validTreeFixture, context: { ...validTreeFixture.context, offsetUnit: 'bytes' } }, treeSchema, treeSchema),
  /not in enum/,
);

const patchSchema = loadedSchemas.get('contracts/schemas/v1/render/patch.schema.json');
validateAgainstSchema({ op: 'text.edit', blockId: 1, offset: 0, deletedLen: 0, unit: 'utf16', insertedRuns: [] }, patchSchema, patchSchema, 'posPatch');
assert.throws(() => validateAgainstSchema({ op: 'dom.mutate', blockId: 1 }, patchSchema, patchSchema), /not in enum/);

const updateSchema = loadedSchemas.get('contracts/schemas/v1/render/update.schema.json');
const validUpdateFixture = {
  fromEpoch: 1,
  toEpoch: 2,
  offsetUnit: 'utf16',
  mode: 'incremental',
  contentOps: [],
  decorationOps: [],
  selection: { kind: 'none' },
  signals: { themeChanged: null, editorModeChanged: null, compositionChanged: false, diagnosticsCount: 0 },
};
validateAgainstSchema(validUpdateFixture, updateSchema, updateSchema, 'posUpdate');
assert.throws(() => validateAgainstSchema({ ...validUpdateFixture, unexpected: true }, updateSchema, updateSchema), /additional property/);

const decSchema = loadedSchemas.get('contracts/schemas/v1/render/decoration.schema.json');
const validDecFixture = {
  id: 1,
  source: 'search',
  role: 'decoration.search_match',
  priority: 10,
  unit: 'utf16',
  target: { kind: 'inline', blockId: 1, start: 0, end: 5 },
  a11yPolicy: { mode: 'hidden' },
};
validateAgainstSchema(validDecFixture, decSchema, decSchema, 'posDecoration');
assert.throws(() => validateAgainstSchema({ ...validDecFixture, role: 'inline.strong' }, decSchema, decSchema), /pattern mismatch/);

const selSchema = loadedSchemas.get('contracts/schemas/v1/render/selection-view.schema.json');
validateAgainstSchema({ kind: 'caret', blockId: 1, offset: 0, affinity: 'downstream', unit: 'utf16' }, selSchema, selSchema, 'posSelection');
assert.throws(() => validateAgainstSchema({ kind: 'caret', blockId: 1, offset: -1, affinity: 'downstream' }, selSchema, selSchema), /below minimum/);

const geomSchema = loadedSchemas.get('contracts/schemas/v1/render/geometry.schema.json');
validateAgainstSchema({ epoch: 1, kind: 'logicalRect', x64: 0, y64: 64, width64: 640, height64: 1280 }, geomSchema, geomSchema, 'posGeometry');
assert.throws(
  () => validateAgainstSchema({ epoch: 1, kind: 'logicalRect', x64: 1.25, y64: 0, width64: 64, height64: 64 }, geomSchema, geomSchema),
  /expected type integer, got number/,
);

const projSchema = loadedSchemas.get('contracts/schemas/v1/render/projection.schema.json');
const validProjFixture = {
  epoch: 1,
  offsetUnit: 'utf16',
  themeMode: 'light',
  editable: true,
  selection: { kind: 'none' },
  composition: null,
  blocks: [
    {
      id: 1,
      parentId: null,
      kind: 'core.paragraph',
      class: 'text',
      role: 'block.paragraph',
      nestingDepth: 1,
      editable: true,
      attrs: {},
      marker: null,
      table: null,
      semantics: { role: 'paragraph' },
      text: 'Hello',
      textLen: 5,
      styleSpans: [],
      decorationSpans: [],
      widgets: [],
      island: null,
      placeholder: null,
    },
  ],
};
validateAgainstSchema(validProjFixture, projSchema, projSchema, 'posProjection');
assert.throws(() => validateAgainstSchema({ ...validProjFixture, themeMode: 'sepia' }, projSchema, projSchema), /not in enum/);

// Positive & negative validation for all 7 Phase 4 boundary schemas
const negSchema = loadedSchemas.get('contracts/schemas/v1/boundary/negotiate.schema.json');
validateAgainstSchema(
  {
    direction: 'host_hello',
    payload: { supportedProtocols: ['1.0'], contractBuildHash: '0123456789abcdef', hostPlatform: 'wasm' },
  },
  negSchema,
  negSchema,
  'posNegotiate',
);
validateAgainstSchema(
  { supportedProtocols: ['1.0'], contractBuildHash: '0123456789abcdef', hostPlatform: 'wasm' },
  negSchema.$defs.HostHello,
  negSchema,
  'posHostHello',
);
assert.throws(
  () =>
    validateAgainstSchema(
      { supportedProtocols: ['v1'], contractBuildHash: '0123456789abcdef', hostPlatform: 'wasm' },
      negSchema.$defs.HostHello,
      negSchema,
    ),
  /pattern mismatch/,
);

const cfgSchema = loadedSchemas.get('contracts/schemas/v1/boundary/config.schema.json');
validateAgainstSchema(
  { protocol: '1.0', loadMode: 'strict', offsetUnit: 'utf16', seed: '42', initialClockMs: '1000' },
  cfgSchema,
  cfgSchema,
  'posCreateConfig',
);
assert.throws(
  () => validateAgainstSchema({ protocol: '1.0', seed: 42 }, cfgSchema, cfgSchema),
  /expected type string/,
);

const envSchema = loadedSchemas.get('contracts/schemas/v1/boundary/envelope.schema.json');
validateAgainstSchema(
  { protocol: '1.0', batchId: 'b-001', onError: 'stop', requests: [{ kind: 'query_state' }] },
  envSchema,
  envSchema,
  'posEnvelope',
);
assert.throws(
  () => validateAgainstSchema({ protocol: '1.0', batchId: 'b-001', onError: 'abort', requests: [] }, envSchema, envSchema),
  /not in enum/,
);

const reqSchema = loadedSchemas.get('contracts/schemas/v1/boundary/request.schema.json');
validateAgainstSchema({ kind: 'command', payload: { name: 'Undo' } }, reqSchema, reqSchema, 'posRequest');
assert.throws(() => validateAgainstSchema({ kind: 'raw_sql' }, reqSchema, reqSchema), /not in enum/);

const resSchema = loadedSchemas.get('contracts/schemas/v1/boundary/result.schema.json');
const validBatchResult = {
  protocol: '1.0',
  batchId: 'b-001',
  replayed: false,
  results: [{ status: 'ok', data: {} }],
  events: [],
  sliceFlags: { selection: false, mode: false, capabilities: false, metadata: false, composition: false, history: false },
};
validateAgainstSchema(validBatchResult, resSchema, resSchema, 'posBatchResult');
assert.throws(
  () => validateAgainstSchema({ ...validBatchResult, results: [{ status: 'crashed' }] }, resSchema, resSchema),
  /not in enum/,
);

const evtSchema = loadedSchemas.get('contracts/schemas/v1/boundary/event.schema.json');
validateAgainstSchema(
  { epoch: '1', seq: '1', revision: '0', kind: 'snapshot', payload: {} },
  evtSchema,
  evtSchema,
  'posEvent',
);
assert.throws(
  () => validateAgainstSchema({ epoch: 1, seq: '1', revision: '0', kind: 'snapshot', payload: {} }, evtSchema, evtSchema),
  /expected type string/,
);

const errSchema = loadedSchemas.get('contracts/schemas/v1/boundary/error.schema.json');
validateAgainstSchema(
  { code: 'EDITOR_FAULTED', errorClass: 'internal', context: { handle: '1' } },
  errSchema,
  errSchema,
  'posBoundaryError',
);
assert.throws(
  () => validateAgainstSchema({ code: 'bad_lower', errorClass: 'internal', context: {} }, errSchema, errSchema),
  /pattern mismatch/,
);

// 4c. Positive & negative validation for Phase 5 extension schemas (§17)
const extManifestSchema = loadedSchemas.get('contracts/schemas/v1/extension/extension-manifest.schema.json');
validateAgainstSchema(
  { id: 'acme.alert', version: '1.0.0', ravzApi: '^1.0', capabilities: ['schema', 'commands'] },
  extManifestSchema,
  extManifestSchema,
  'posExtManifest',
);
assert.throws(
  () =>
    validateAgainstSchema(
      { id: 'InvalidUpper', version: '1.0.0', ravzApi: '^1.0', capabilities: [] },
      extManifestSchema,
      extManifestSchema,
    ),
  /pattern mismatch/,
);

const extContribSchema = loadedSchemas.get('contracts/schemas/v1/extension/contributions.schema.json');
validateAgainstSchema(
  {
    blocks: [{ kind: 'acme.alert.banner', kindVersion: 1, textCapability: 'rich' }],
    commands: [{ id: 'acme.alert.insert', template: [{ op: 'insert_text' }] }],
  },
  extContribSchema,
  extContribSchema,
  'posExtContrib',
);
assert.throws(
  () =>
    validateAgainstSchema(
      { blocks: [{ kind: 'acme.alert.banner', textCapability: 'arbitrary_html' }] },
      extContribSchema,
      extContribSchema,
    ),
  /not in enum/,
);

const extDiagSchema = loadedSchemas.get('contracts/schemas/v1/extension/ext-diagnostics.schema.json');
validateAgainstSchema(
  { code: 'EXT-010', severity: 'warning', extension: 'acme.loser', message: 'shortcut conflict' },
  extDiagSchema,
  extDiagSchema,
  'posExtDiag',
);
assert.throws(
  () =>
    validateAgainstSchema(
      { code: 'ext-lower', severity: 'warning', extension: 'acme.x', message: 'bad' },
      extDiagSchema,
      extDiagSchema,
    ),
  /pattern mismatch/,
);

const extQuerySchema = loadedSchemas.get('contracts/schemas/v1/extension/ext-query.schema.json');
validateAgainstSchema(
  {
    resolvedOrder: ['acme.alert'],
    schemaFingerprint: 'a'.repeat(64),
    canonicalMarkOrder: [],
    statuses: [
      {
        id: 'acme.alert',
        version: '1.0.0',
        state: 'active',
        priority: 0,
        usesExperimental: false,
        quarantined: false,
        totalFaults: '0',
        contentHash: 'b'.repeat(64),
      },
    ],
    diagnostics: [],
  },
  extQuerySchema,
  extQuerySchema,
  'posExtQuery',
);
assert.throws(
  () =>
    validateAgainstSchema(
      {
        resolvedOrder: [],
        schemaFingerprint: 'short',
        canonicalMarkOrder: [],
        statuses: [],
        diagnostics: [],
      },
      extQuerySchema,
      extQuerySchema,
    ),
  /below minLength/,
);

const extPackSchema = loadedSchemas.get('contracts/schemas/v1/extension/test-handler-pack.schema.json');
validateAgainstSchema(
  { kind: 'command', extensionId: 'test.pack', handlerName: 'echo_insert', revision: '1' },
  extPackSchema,
  extPackSchema,
  'posExtPack',
);
assert.throws(
  () => validateAgainstSchema({ kind: 'eval_js', extensionId: 'test.pack', handlerName: 'x' }, extPackSchema, extPackSchema),
  /not in enum/,
);

// 5. Validate skeleton & render vectors against vector.schema.json rules & error registry
const vectorSchema = loadedSchemas.get('contracts/schemas/v1/vector.schema.json');

export function validateVectorObject(vec, registrySet) {
  validateAgainstSchema(vec, vectorSchema, vectorSchema, vec.id || 'vector');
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

// Negative fixture proof: malformed vector, unexpected key, & unregistered error code MUST fail
assert.throws(
  () => validateVectorObject({ id: 'BAD', contract_version: 1, area: 'skeleton', description: 'x', covers: [], input: {}, expected: {} }, codeSet),
  /pattern mismatch/,
);
assert.throws(
  () => validateVectorObject({ id: 'skeleton-neg-001', contract_version: 1, area: 'skeleton', description: 'x', covers: [], input: {}, expected_error: 'UNREGISTERED_CODE' }, codeSet),
  /unregistered expected_error/,
);
assert.throws(
  () => validateVectorObject({ id: 'render-neg-001', contract_version: 1, area: 'render', description: 'x', covers: [], input: {}, expected: {}, extra: 1 }, codeSet),
  /additional property/,
);

const seenIds = new Set();
let skelCount = 0;
let renderVecCount = 0;

for (const file of walkJsonFiles(path.join(ROOT, 'contracts/vectors/skeleton'))) {
  const vec = JSON.parse(fs.readFileSync(file, 'utf8'));
  validateVectorObject(vec, codeSet);
  assert.ok(!seenIds.has(vec.id), `duplicate vector id ${vec.id}`);
  seenIds.add(vec.id);
  skelCount++;
}

for (const file of walkJsonFiles(path.join(ROOT, 'contracts/vectors/render'))) {
  const vec = JSON.parse(fs.readFileSync(file, 'utf8'));
  validateVectorObject(vec, codeSet);
  assert.equal(vec.area, 'render', `${file}: area must be render`);
  assert.ok(!seenIds.has(vec.id), `duplicate vector id ${vec.id}`);
  seenIds.add(vec.id);
  renderVecCount++;
}

let apiVecCount = 0;
for (const file of walkJsonFiles(path.join(ROOT, 'contracts/vectors/api'))) {
  const vec = JSON.parse(fs.readFileSync(file, 'utf8'));
  validateVectorObject(vec, codeSet);
  assert.equal(vec.area, 'api', `${file}: area must be api`);
  assert.ok(!seenIds.has(vec.id), `duplicate vector id ${vec.id}`);
  seenIds.add(vec.id);
  apiVecCount++;
}

let extVecCount = 0;
for (const file of walkJsonFiles(path.join(ROOT, 'contracts/vectors/extension'))) {
  const vec = JSON.parse(fs.readFileSync(file, 'utf8'));
  validateVectorObject(vec, codeSet);
  assert.equal(vec.area, 'ext', `${file}: area must be ext`);
  assert.ok(!seenIds.has(vec.id), `duplicate vector id ${vec.id}`);
  seenIds.add(vec.id);
  extVecCount++;
}

// Validate contracts/api/{tiers,deprecations}.json + all 5 snapshots against API governance schemas (pos+neg)
const tiersSchema = loadedSchemas.get('contracts/schemas/v1/api/tiers.schema.json');
validateAgainstSchema(readJson('contracts/api/tiers.json'), tiersSchema, tiersSchema, 'tiers.json');
assert.throws(
  () => validateAgainstSchema({ contractVersion: 1, sdkVersion: '0.1.0', freezeStatus: 'invalid', surfaces: {} }, tiersSchema, tiersSchema, 'tiers-neg'),
  /not in enum/,
);

const depSchema = loadedSchemas.get('contracts/schemas/v1/api/deprecations.schema.json');
validateAgainstSchema(readJson('contracts/api/deprecations.json'), depSchema, depSchema, 'deprecations.json');
assert.throws(
  () => validateAgainstSchema({ contractVersion: 1, policy: { minimumMinorReleasesBeforeMajorRemoval: 0, earliestRemovalBoundary: 'next-major-after-minimum-window' }, deprecations: [] }, depSchema, depSchema, 'dep-neg'),
  /below minimum/,
);

const snapSchema = loadedSchemas.get('contracts/schemas/v1/api/snapshot.schema.json');
for (const lang of ['rust', 'typescript', 'swift', 'kotlin', 'dart']) {
  const snap = readJson(`contracts/api/snapshots/${lang}/public-api.snapshot.json`);
  validateAgainstSchema(snap, snapSchema, snapSchema, `snapshot.${lang}`);
}

console.log(
  `[verify-contracts] OK — ${META_SCHEMAS.length} meta-schemas, ${RENDER_SCHEMAS.length} render schemas, ${BOUNDARY_SCHEMAS.length} boundary schemas, ${EXTENSION_SCHEMAS.length} extension schemas, ${API_GOVERNANCE_SCHEMAS.length} API governance schemas (pos+neg verified), ${codeSet.size} error codes, roles+a11y contracts, ${skelCount} skeleton vectors, ${renderVecCount} render vectors, ${apiVecCount} api vectors, and ${extVecCount} ext vectors validated.`,
);
