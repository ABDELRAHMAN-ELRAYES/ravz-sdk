import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const VECTORS_DIR = path.join(ROOT, 'contracts/vectors');
const CODES_PATH = path.join(ROOT, 'contracts/errors/codes.json');

const ALLOWED_PROVENANCE = new Set(['oracle', 'hand-derived', 'spec']);

export function assertNoFloatLiteralsInJsonText(rawText, label) {
  let inString = false;
  let escaped = false;
  for (let i = 0; i < rawText.length; i++) {
    const ch = rawText[i];
    if (inString) {
      if (escaped) {
        escaped = false;
      } else if (ch === '\\') {
        escaped = true;
      } else if (ch === '"') {
        inString = false;
      }
      continue;
    }
    if (ch === '"') {
      inString = true;
      continue;
    }
    if (ch === '-' || (ch >= '0' && ch <= '9')) {
      let j = i + 1;
      while (j < rawText.length && /[0-9.eE+-]/.test(rawText[j])) j++;
      const token = rawText.slice(i, j);
      if (token.includes('.') || token.includes('e') || token.includes('E')) {
        throw new Error(`${label}: floating-point JSON number literal '${token}' forbidden in render contract`);
      }
      const n = Number(token);
      assert.ok(Number.isSafeInteger(n), `${label}: integer '${token}' exceeds safe integer range`);
      i = j - 1;
    }
  }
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

export function assertFloatFreeJson(val, ctx) {
  if (typeof val === 'number') {
    assert.ok(
      Number.isInteger(val) && Number.isSafeInteger(val),
      `${ctx}: floating-point or unsafe integer ${val} is prohibited in render contracts/vectors`,
    );
    return;
  }
  if (Array.isArray(val)) {
    for (let i = 0; i < val.length; i++) assertFloatFreeJson(val[i], `${ctx}[${i}]`);
    return;
  }
  if (val && typeof val === 'object') {
    for (const [k, v] of Object.entries(val)) {
      assertFloatFreeJson(v, `${ctx}.${k}`);
    }
  }
}

export function validateProvenanceRecord(obj, label, registeredCodes) {
  assert.ok(obj && typeof obj === 'object', `${label}: must be a JSON object`);
  if (obj.provenance === 'implementation-output') {
    throw new Error(`${label}: forbidden provenance 'implementation-output' (circular tautology prohibited)`);
  }
  assert.ok(
    typeof obj.provenance === 'string' && ALLOWED_PROVENANCE.has(obj.provenance),
    `${label}: missing or invalid provenance '${obj.provenance}' (expected one of oracle, hand-derived, spec)`,
  );

  // Phase 3+ strict provenance metadata & float-free enforcement on render, api, & ext vectors
  if (
    obj.area === 'render' ||
    obj.area === 'api' ||
    obj.area === 'ext' ||
    label.includes('vectors/render/') ||
    label.includes('vectors/api/') ||
    label.includes('vectors/extension/')
  ) {
    assertFloatFreeJson(obj, label);
    if (obj.provenance === 'hand-derived') {
      assert.ok(
        typeof obj.rationale === 'string' && obj.rationale.trim().length >= 8,
        `${label}: hand-derived render/api vector requires non-empty 'rationale'`,
      );
    }
    if (obj.provenance === 'spec') {
      assert.ok(
        typeof obj.citation === 'string' && obj.citation.trim().length >= 4,
        `${label}: spec render/api vector requires non-empty 'citation'`,
      );
    }
  }

  // Verify any referenced error codes exist in contracts/errors/codes.json
  const checkCode = (code, ctx) => {
    if (typeof code === 'string' && code.length > 0) {
      assert.ok(registeredCodes.has(code), `${label} (${ctx}): unregistered error code '${code}'`);
    }
  };

  if (obj.expected_error) checkCode(obj.expected_error, 'expected_error');
  if (Array.isArray(obj.covers)) {
    for (const c of obj.covers) checkCode(c, 'covers');
  }
  if (Array.isArray(obj.vectors)) {
    assert.ok(obj.vectors.length > 0, `${label}: suite vectors array must not be empty`);
    const seenIds = new Set();
    for (const v of obj.vectors) {
      assert.ok(typeof v.id === 'string' && v.id.length > 0, `${label}: vector missing string id`);
      assert.ok(!seenIds.has(v.id), `${label}: duplicate vector id '${v.id}'`);
      seenIds.add(v.id);
      if (v.provenance !== undefined) {
        if (v.provenance === 'implementation-output') {
          throw new Error(`${label}#${v.id}: forbidden provenance 'implementation-output'`);
        }
        assert.ok(ALLOWED_PROVENANCE.has(v.provenance), `${label}#${v.id}: invalid provenance '${v.provenance}'`);
      }
      if (v.expectError) checkCode(v.expectError, `${v.id}.expectError`);
      if (Array.isArray(v.steps)) {
        for (const step of v.steps) {
          if (step.expectError) checkCode(step.expectError, `${v.id}.step.expectError`);
        }
      }
    }
  }
}

export function guardRegenerationArgs(argv) {
  const regenIdx = argv.indexOf('--regenerate');
  if (regenIdx === -1) return null;
  const hasAccept = argv.includes('--accept');
  const reasonIdx = argv.indexOf('--reason');
  const reason = reasonIdx !== -1 ? argv[reasonIdx + 1] : '';
  if (!hasAccept || !reason || reason.startsWith('--') || reason.trim().length < 8) {
    throw new Error(
      '[verify-vectors] REFUSED: vector expectation regeneration requires explicit --accept and --reason "<explanation >= 8 chars>". Never bless implementation output silently.',
    );
  }
  return { reason: reason.trim() };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const argv = process.argv.slice(2);
  const regen = guardRegenerationArgs(argv);

  const errorReg = JSON.parse(fs.readFileSync(CODES_PATH, 'utf8'));
  const registeredCodes = new Set(errorReg.errors.map((e) => e.code));

  // Self-test negative proofs: implementation-output, missing rationale/citation, float, & missing --accept MUST be rejected
  assert.throws(
    () => validateProvenanceRecord({ provenance: 'implementation-output' }, 'neg-test', registeredCodes),
    /forbidden provenance 'implementation-output'/,
  );
  assert.throws(
    () => validateProvenanceRecord({ area: 'render', provenance: 'hand-derived' }, 'neg-render-hand', registeredCodes),
    /requires non-empty 'rationale'/,
  );
  assert.throws(
    () => validateProvenanceRecord({ area: 'render', provenance: 'spec' }, 'neg-render-spec', registeredCodes),
    /requires non-empty 'citation'/,
  );
  assert.throws(
    () => validateProvenanceRecord({ area: 'render', provenance: 'oracle', input: { badFloat: 1.5 } }, 'neg-render-float', registeredCodes),
    /floating-point or unsafe integer/,
  );
  assert.throws(
    () => assertNoFloatLiteralsInJsonText('{"area":"render","x":1.0}', 'neg-render-raw-float'),
    /floating-point JSON number literal/,
  );
  assert.throws(() => guardRegenerationArgs(['--regenerate']), /REFUSED/);
  assert.throws(() => guardRegenerationArgs(['--regenerate', '--accept']), /REFUSED/);

  const files = walkJsonFiles(VECTORS_DIR);
  assert.ok(files.length > 0, 'no conformance vector files found under contracts/vectors');

  let vectorCount = 0;
  for (const file of files) {
    const rel = path.relative(ROOT, file);
    const raw = fs.readFileSync(file, 'utf8');
    const parsed = JSON.parse(raw);
    if (
      parsed.area === 'render' ||
      parsed.area === 'api' ||
      parsed.area === 'ext' ||
      rel.includes('vectors/render/') ||
      rel.includes('vectors/api/') ||
      rel.includes('vectors/extension/')
    ) {
      assertNoFloatLiteralsInJsonText(raw, rel);
    }
    validateProvenanceRecord(parsed, rel, registeredCodes);
    vectorCount += Array.isArray(parsed.vectors) ? parsed.vectors.length : 1;
  }

  if (regen) {
    console.log(`[verify-vectors] Guarded regeneration authorized (reason: "${regen.reason}").`);
  }
  console.log(
    `[verify-vectors] OK — ${files.length} vector files (${vectorCount} vectors) verified for non-circular provenance, float-free numbers, and registered error codes.`,
  );
}
