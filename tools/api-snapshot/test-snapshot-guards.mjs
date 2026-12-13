import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  classifySnapshotDiff,
  verifyWorkspaceApiGovernance,
} from './verify-snapshots.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');

const COPY_PATHS = [
  'crates/ravz-api/src',
  'crates/ravz-extension/src',
  'packages/core/src',
  'packages/core/tsconfig.json',
  'packages/core/tsconfig.build.json',
  'packages/core/package.json',
  'packages/web/src',
  'packages/web/tsconfig.json',
  'packages/web/tsconfig.build.json',
  'packages/web/package.json',
  'packages/react/src',
  'packages/react/tsconfig.json',
  'packages/react/tsconfig.build.json',
  'packages/react/package.json',
  'packages/wasm/src',
  'packages/wasm/package.json',
  'native/ios/Sources/RavzCore',
  'native/android/ravz-core/src',
  'tools/codegen/generated/dart',
  'contracts/api',
  'docs/api-review-log.md',
];

function createSandbox() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ravz-api-guard-test-'));
  for (const rel of COPY_PATHS) {
    const src = path.join(ROOT, rel);
    const dst = path.join(dir, rel);
    fs.mkdirSync(path.dirname(dst), { recursive: true });
    fs.cpSync(src, dst, { recursive: true });
  }
  return dir;
}

function withSandbox(fn) {
  const dir = createSandbox();
  try {
    fn(dir);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

// 0. Baseline sanity check
withSandbox((dir) => {
  const okRes = verifyWorkspaceApiGovernance(dir);
  assert.equal(okRes.ok, true, `Baseline sandbox must pass: ${JSON.stringify(okRes.errors)}`);
});

// 1. Unannotated public symbol MUST fail (`UNANNOTATED_PUBLIC_SYMBOL`)
withSandbox((dir) => {
  const rustLib = path.join(dir, 'crates/ravz-api/src/lib.rs');
  fs.appendFileSync(rustLib, '\npub fn unannotated_accidental_fn() -> u32 { 42 }\n', 'utf8');
  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(
    res.errors.some(
      (e) => e.code === 'UNANNOTATED_PUBLIC_SYMBOL' && e.symbol === 'unannotated_accidental_fn',
    ),
    `Expected UNANNOTATED_PUBLIC_SYMBOL, got: ${JSON.stringify(res.errors)}`,
  );
});

// 2. Unreviewed stable addition MUST fail (`ADDITIVE_STABLE` + `MISSING_REVIEW_LOG_ENTRY`)
withSandbox((dir) => {
  const rustLib = path.join(dir, 'crates/ravz-api/src/lib.rs');
  let src = fs.readFileSync(rustLib, 'utf8');
  src = src.replace(
    'pub const EXPORT_MANIFEST: &[ExportEntry] = &[',
    '/// @tier stable\npub fn unreviewed_stable_addition() -> bool { true }\n\npub const EXPORT_MANIFEST: &[ExportEntry] = &[\n    ExportEntry { symbol: "unreviewed_stable_addition", tier: ExportTier::Stable },',
  );
  fs.writeFileSync(rustLib, src, 'utf8');

  const tiersPath = path.join(dir, 'contracts/api/tiers.json');
  const tiers = JSON.parse(fs.readFileSync(tiersPath, 'utf8'));
  tiers.surfaces.rust.symbols.push({
    symbol: 'unreviewed_stable_addition',
    kind: 'function',
    tier: 'stable',
  });
  fs.writeFileSync(tiersPath, JSON.stringify(tiers, null, 2), 'utf8');

  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(res.errors.some((e) => e.code === 'ADDITIVE_STABLE'));
  assert.ok(res.errors.some((e) => e.code === 'MISSING_REVIEW_LOG_ENTRY'));
});

// 3. Removing a stable symbol without deprecation MUST fail (`BREAKING_REMOVAL`)
withSandbox((dir) => {
  const tsIndex = path.join(dir, 'packages/core/src/index.ts');
  let src = fs.readFileSync(tsIndex, 'utf8');
  src = src.replace('  negotiate,\n', '');
  src = src.replace("  { symbol: 'negotiate', tier: 'stable' },\n", '');
  fs.writeFileSync(tsIndex, src, 'utf8');

  const tiersPath = path.join(dir, 'contracts/api/tiers.json');
  const tiers = JSON.parse(fs.readFileSync(tiersPath, 'utf8'));
  tiers.surfaces.typescript.symbols = tiers.surfaces.typescript.symbols.filter(
    (s) => s.symbol !== 'negotiate',
  );
  fs.writeFileSync(tiersPath, JSON.stringify(tiers, null, 2), 'utf8');

  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(
    res.errors.some((e) => e.code === 'BREAKING_REMOVAL' && e.symbol === 'negotiate'),
    `Expected BREAKING_REMOVAL on negotiate, got: ${JSON.stringify(res.errors)}`,
  );
});

// 4. Changing a stable Swift method signature MUST fail (`BREAKING_SIGNATURE_CHANGE`)
withSandbox((dir) => {
  const swiftFile = path.join(dir, 'native/ios/Sources/RavzCore/RavzCore.swift');
  let src = fs.readFileSync(swiftFile, 'utf8');
  src = src.replace(
    'public func drain() throws -> Data {',
    'public func drain(limit: Int) throws -> Data {',
  );
  fs.writeFileSync(swiftFile, src, 'utf8');

  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(
    res.errors.some((e) => e.code === 'BREAKING_SIGNATURE_CHANGE' && e.symbol === 'RavzEditor'),
    `Expected BREAKING_SIGNATURE_CHANGE on RavzEditor, got: ${JSON.stringify(res.errors)}`,
  );
});

// 5. Tier disagreement between source annotation and `tiers.json` MUST fail (`TIER_MISMATCH`)
withSandbox((dir) => {
  const tiersPath = path.join(dir, 'contracts/api/tiers.json');
  const tiers = JSON.parse(fs.readFileSync(tiersPath, 'utf8'));
  const target = tiers.surfaces.kotlin.symbols.find((s) => s.symbol === 'RavzEditor');
  target.tier = 'experimental';
  fs.writeFileSync(tiersPath, JSON.stringify(tiers, null, 2), 'utf8');

  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(
    res.errors.some((e) => e.code === 'TIER_MISMATCH' && e.symbol === 'RavzEditor'),
    `Expected TIER_MISMATCH on Kotlin RavzEditor, got: ${JSON.stringify(res.errors)}`,
  );
});

// 6. Third-party / raw FFI bridge type leak MUST fail (`THIRD_PARTY_TYPE_LEAK`)
withSandbox((dir) => {
  const ktFile = path.join(
    dir,
    'native/android/ravz-core/src/main/kotlin/dev/ravz/core/RavzEditor.kt',
  );
  let src = fs.readFileSync(ktFile, 'utf8');
  src = src.replace(
    'override fun close() {',
    'fun leakRawJna(): com.sun.jna.Pointer? = null\n    override fun close() {',
  );
  fs.writeFileSync(ktFile, src, 'utf8');

  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(
    res.errors.some((e) => e.code === 'THIRD_PARTY_TYPE_LEAK' && e.language === 'kotlin'),
    `Expected THIRD_PARTY_TYPE_LEAK in Kotlin, got: ${JSON.stringify(res.errors)}`,
  );
});

// 7. Internal symbol referenced in stable signature MUST fail (`INTERNAL_TYPE_IN_STABLE_SIG`)
withSandbox((dir) => {
  const rustLib = path.join(dir, 'crates/ravz-api/src/lib.rs');
  let src = fs.readFileSync(rustLib, 'utf8');
  src = src.replace(
    '/// @tier stable\npub const EXPORT_MANIFEST: &[ExportEntry] = &[',
    '/// @tier stable\npub fn leaky_stable_fn(_x: legacy_ffi_seam::doc::Document) {}\n\n/// @tier stable\npub const EXPORT_MANIFEST: &[ExportEntry] = &[\n    ExportEntry { symbol: "leaky_stable_fn", tier: ExportTier::Stable },',
  );
  fs.writeFileSync(rustLib, src, 'utf8');

  const tiersPath = path.join(dir, 'contracts/api/tiers.json');
  const tiers = JSON.parse(fs.readFileSync(tiersPath, 'utf8'));
  tiers.surfaces.rust.symbols.push({
    symbol: 'leaky_stable_fn',
    kind: 'function',
    tier: 'stable',
  });
  fs.writeFileSync(tiersPath, JSON.stringify(tiers, null, 2), 'utf8');

  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(
    res.errors.some(
      (e) => e.code === 'INTERNAL_TYPE_IN_STABLE_SIG' && e.symbol === 'leaky_stable_fn',
    ),
    `Expected INTERNAL_TYPE_IN_STABLE_SIG, got: ${JSON.stringify(res.errors)}`,
  );
});

// 8. Extractor version mismatch is classified as `TOOLING_DRIFT`, distinct from `API_CHANGE` (`§12.3`)
{
  const baseSnap = JSON.parse(
    fs.readFileSync(
      path.join(ROOT, 'contracts/api/snapshots/rust/public-api.snapshot.json'),
      'utf8',
    ),
  );
  const olderToolSnap = { ...baseSnap, extractorVersion: '0.9.0' };
  const drift = classifySnapshotDiff(olderToolSnap, baseSnap);
  assert.equal(drift.hasDrift, true);
  assert.equal(drift.driftKind, 'TOOLING_DRIFT');
  assert.equal(drift.highestImpact, 'tooling-drift');
}

// 9. Unannotated public export in `@ravz/web` (`typescript_web`) MUST fail (`UNANNOTATED_PUBLIC_SYMBOL`)
withSandbox((dir) => {
  const webIdx = path.join(dir, 'packages/web/src/index.ts');
  fs.appendFileSync(webIdx, '\nexport const unannotatedWebHelper = 123;\n', 'utf8');
  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(
    res.errors.some(
      (e) =>
        e.code === 'UNANNOTATED_PUBLIC_SYMBOL' &&
        e.language === 'typescript_web' &&
        e.symbol === 'unannotatedWebHelper',
    ),
    `Expected UNANNOTATED_PUBLIC_SYMBOL on typescript_web, got: ${JSON.stringify(res.errors)}`,
  );
});

// 10. Internal wrapper / disallowed import leaking into `@ravz/react` `.d.ts` MUST fail (`THIRD_PARTY_TYPE_LEAK`)
withSandbox((dir) => {
  const reactIdx = path.join(dir, 'packages/react/src/index.ts');
  fs.appendFileSync(
    reactIdx,
    "\nexport type { FloatingPositionAdapter } from './primitives/internal/overlay-adapters';\n",
    'utf8',
  );
  const tiersPath = path.join(dir, 'contracts/api/tiers.json');
  const tiers = JSON.parse(fs.readFileSync(tiersPath, 'utf8'));
  tiers.surfaces.typescript_react.symbols.push({
    symbol: 'FloatingPositionAdapter',
    kind: 'interface',
    tier: 'experimental',
  });
  fs.writeFileSync(tiersPath, JSON.stringify(tiers, null, 2), 'utf8');

  const res = verifyWorkspaceApiGovernance(dir);
  assert.equal(res.ok, false);
  assert.ok(
    res.errors.some((e) => e.code === 'THIRD_PARTY_TYPE_LEAK' && e.language === 'typescript_react'),
    `Expected THIRD_PARTY_TYPE_LEAK on typescript_react, got: ${JSON.stringify(res.errors)}`,
  );
});

console.log(
  '[test-snapshot-guards] OK — all 10 negative API governance fixtures failed with exact expected codes across Rust, Swift, @ravz/core, @ravz/web, and @ravz/react.',
);
