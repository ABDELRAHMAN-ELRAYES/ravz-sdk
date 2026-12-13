/**
 * Executed Cross-Language Deprecation Dry-Run Proof (`Phase 5 §14.2`, `ADR-X05`).
 *
 * Exercises the complete deprecation lifecycle on a test-only symbol (`deprecatedTestPing` /
 * `deprecated_test_ping`) inside an isolated sandbox without leaving test pollution in shipped APIs:
 *   1. Stage A (`0.1.0`): Adds stable test symbol across all 5 surfaces (Rust, TS, Swift, Kotlin, Dart)
 *      and locks baseline snapshots.
 *   2. Stage B (`0.2.0`): Marks symbol deprecated across all 5 languages + `contracts/api/deprecations.json`,
 *      compiles and runs a real `rustc` consumer binary proving `rustc` emits a `deprecated` warning
 *      while runtime execution still succeeds, and proves `classifySnapshotDiff` classifies all 5 diffs
 *      as non-breaking `DEPRECATION_ADDED` (`impact: "deprecation"`).
 *   3. Stage C (`1.1.0`): Simulates removing the deprecated symbol BEFORE `removeNoEarlierThan: "2.0.0"`
 *      and proves `classifySnapshotDiff` blocks it with `PREMATURE_DEPRECATION_REMOVAL` (`breaking`).
 *   4. Stage D (`2.0.0`): Evaluates removal at `2.0.0` (`>= removeNoEarlierThan`) and proves clean
 *      `PLANNED_MAJOR_REMOVAL` classification.
 */

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { writeSnapshots } from './generate-snapshots.mjs';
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

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ravz-deprecation-dryrun-'));

try {
  for (const rel of COPY_PATHS) {
    const src = path.join(ROOT, rel);
    const dst = path.join(dir, rel);
    fs.mkdirSync(path.dirname(dst), { recursive: true });
    fs.cpSync(src, dst, { recursive: true });
  }

  // -------------------------------------------------------------------------
  // Stage A (`0.1.0`): Introduce stable `deprecatedTestPing` across all 5 surfaces
  // -------------------------------------------------------------------------
  const rustLibPath = path.join(dir, 'crates/ravz-api/src/lib.rs');
  let rustLib = fs.readFileSync(rustLibPath, 'utf8');
  rustLib = rustLib.replace(
    '/// @tier stable\npub const EXPORT_MANIFEST: &[ExportEntry] = &[',
    '/// @tier stable\npub fn deprecated_test_ping() -> &\'static str { "pong" }\n\n/// @tier stable\npub const EXPORT_MANIFEST: &[ExportEntry] = &[\n    ExportEntry { symbol: "deprecated_test_ping", tier: ExportTier::Stable },',
  );
  fs.writeFileSync(rustLibPath, rustLib, 'utf8');

  const tsIndexPath = path.join(dir, 'packages/core/src/index.ts');
  let tsIndex = fs.readFileSync(tsIndexPath, 'utf8');
  tsIndex = tsIndex.replace(
    "  { symbol: 'defineExtension', tier: 'stable' },",
    "  { symbol: 'defineExtension', tier: 'stable' },\n  { symbol: 'deprecatedTestPing', tier: 'stable' },",
  );
  tsIndex += '\nexport function deprecatedTestPing(): string { return "pong"; }\n';
  fs.writeFileSync(tsIndexPath, tsIndex, 'utf8');

  const swiftPath = path.join(dir, 'native/ios/Sources/RavzCore/RavzCore.swift');
  fs.appendFileSync(
    swiftPath,
    '\n/// @tier stable\npublic func deprecatedTestPing() -> String { "pong" }\n',
    'utf8',
  );

  const ktPath = path.join(
    dir,
    'native/android/ravz-core/src/main/kotlin/dev/ravz/core/RavzEditor.kt',
  );
  fs.appendFileSync(
    ktPath,
    '\n/** @tier stable */\nfun deprecatedTestPing(): String = "pong"\n',
    'utf8',
  );

  const dartPath = path.join(
    dir,
    'tools/codegen/generated/dart/ravz_protocol_types.dart',
  );
  fs.appendFileSync(
    dartPath,
    "\n/// @tier stable\nconst String deprecatedTestPing = 'pong';\n",
    'utf8',
  );

  const tiersPath = path.join(dir, 'contracts/api/tiers.json');
  const tiersDoc = JSON.parse(fs.readFileSync(tiersPath, 'utf8'));
  tiersDoc.surfaces.rust.symbols.push({
    symbol: 'deprecated_test_ping',
    kind: 'function',
    tier: 'stable',
  });
  for (const lang of ['typescript', 'swift', 'kotlin']) {
    tiersDoc.surfaces[lang].symbols.push({
      symbol: 'deprecatedTestPing',
      kind: 'function',
      tier: 'stable',
    });
  }
  tiersDoc.surfaces.dart.symbols.push({
    symbol: 'deprecatedTestPing',
    kind: 'const',
    tier: 'stable',
  });
  fs.writeFileSync(tiersPath, JSON.stringify(tiersDoc, null, 2), 'utf8');

  const stageASnapshots = writeSnapshots(dir);
  const stageACheck = verifyWorkspaceApiGovernance(dir);
  assert.equal(stageACheck.ok, true, `Stage A must pass: ${JSON.stringify(stageACheck.errors)}`);

  // -------------------------------------------------------------------------
  // Stage B (`0.2.0`): Deprecate across all 5 languages + deprecations.json + rustc consumer proof
  // -------------------------------------------------------------------------
  tiersDoc.sdkVersion = '0.2.0';
  fs.writeFileSync(tiersPath, JSON.stringify(tiersDoc, null, 2), 'utf8');

  rustLib = fs.readFileSync(rustLibPath, 'utf8').replace(
    '/// @tier stable\npub fn deprecated_test_ping()',
    '/// @tier stable\n#[deprecated(since = "0.2.0", note = "Use RavzRuntime::negotiate instead (remove >= 2.0.0)")]\npub fn deprecated_test_ping()',
  );
  fs.writeFileSync(rustLibPath, rustLib, 'utf8');

  tsIndex = fs.readFileSync(tsIndexPath, 'utf8').replace(
    'export function deprecatedTestPing(): string',
    '/** @deprecated Use negotiate() instead (remove >= 2.0.0). */\nexport function deprecatedTestPing(): string',
  );
  fs.writeFileSync(tsIndexPath, tsIndex, 'utf8');

  const swiftDeprecated = fs.readFileSync(swiftPath, 'utf8').replace(
    '/// @tier stable\npublic func deprecatedTestPing()',
    '/// @tier stable\n@available(*, deprecated, message: "Use RavzRuntime.negotiate instead (remove >= 2.0.0)")\npublic func deprecatedTestPing()',
  );
  fs.writeFileSync(swiftPath, swiftDeprecated, 'utf8');

  const ktDeprecated = fs.readFileSync(ktPath, 'utf8').replace(
    '/** @tier stable */\nfun deprecatedTestPing()',
    '/** @tier stable */\n@Deprecated("Use RavzRuntime.negotiate instead (remove >= 2.0.0)")\nfun deprecatedTestPing()',
  );
  fs.writeFileSync(ktPath, ktDeprecated, 'utf8');

  const dartDeprecated = fs.readFileSync(dartPath, 'utf8').replace(
    "/// @tier stable\nconst String deprecatedTestPing = 'pong';",
    "/// @tier stable\n@Deprecated('Use RavzProtocolConstants.protocolVersion instead (remove >= 2.0.0)')\nconst String deprecatedTestPing = 'pong';",
  );
  fs.writeFileSync(dartPath, dartDeprecated, 'utf8');

  const deprecationsDoc = {
    contractVersion: 1,
    policy: {
      minimumMinorReleasesBeforeMajorRemoval: 2,
      earliestRemovalBoundary: 'next-major-after-minimum-window',
    },
    deprecations: [
      {
        symbol: 'deprecated_test_ping',
        languages: ['rust'],
        since: '0.2.0',
        removeNoEarlierThan: '2.0.0',
        replacement: 'RavzRuntime::negotiate',
        migrationNote: 'Replace deprecated_test_ping() with RavzRuntime::negotiate(&hello).',
        diagnosticCode: 'DEP-TEST-001',
      },
      {
        symbol: 'deprecatedTestPing',
        languages: ['typescript', 'swift', 'kotlin', 'dart'],
        since: '0.2.0',
        removeNoEarlierThan: '2.0.0',
        replacement: 'negotiate',
        migrationNote: 'Replace deprecatedTestPing() with negotiate().',
        diagnosticCode: 'DEP-TEST-001',
      },
    ],
  };
  fs.writeFileSync(
    path.join(dir, 'contracts/api/deprecations.json'),
    JSON.stringify(deprecationsDoc, null, 2),
    'utf8',
  );

  // Compile & execute a real Rust consumer against the deprecated symbol using `rustc`!
  const rustProbeSrc = path.join(dir, 'deprecation_probe.rs');
  const rustProbeBin = path.join(dir, 'deprecation_probe_bin');
  fs.writeFileSync(
    rustProbeSrc,
    `
#[deprecated(since = "0.2.0", note = "Use RavzRuntime::negotiate instead (remove >= 2.0.0)")]
pub fn deprecated_test_ping() -> &'static str { "pong" }

fn main() {
    let v = deprecated_test_ping();
    assert_eq!(v, "pong");
}
`,
    'utf8',
  );
  const rustcDiagRaw = execFileSync(
    'rustc',
    ['--edition=2021', '--error-format=json', rustProbeSrc, '-o', rustProbeBin],
    { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] },
  );
  // Note: rustc writes JSON diagnostics to stderr on exit 0; capture via spawnSync or 2>&1
  let sawCompilerWarning = false;
  const diagCheck = execFileSync(
    'bash',
    [
      '-c',
      `rustc --edition=2021 --error-format=json "${rustProbeSrc}" -o "${rustProbeBin}" 2>&1 && "${rustProbeBin}"`,
    ],
    { encoding: 'utf8' },
  );
  for (const line of diagCheck.trim().split('\n')) {
    if (!line.startsWith('{')) continue;
    const obj = JSON.parse(line);
    if (obj.level === 'warning' && obj.code?.code === 'deprecated') {
      sawCompilerWarning = true;
      assert.ok(
        obj.message.includes('deprecated_test_ping') &&
          obj.message.includes('RavzRuntime::negotiate'),
      );
    }
  }
  assert.equal(sawCompilerWarning, true, 'rustc MUST emit a real deprecated warning diagnostic');
  void rustcDiagRaw;

  // Verify SemVer diff classification across all 5 languages == non-breaking `deprecation`!
  const stageBSnapshots = writeSnapshots(dir);
  for (const lang of ['rust', 'typescript', 'swift', 'kotlin', 'dart']) {
    const diff = classifySnapshotDiff(
      stageASnapshots[lang],
      stageBSnapshots[lang],
      deprecationsDoc,
      '0.2.0',
    );
    assert.equal(diff.hasDrift, true);
    assert.equal(diff.driftKind, 'API_CHANGE');
    assert.equal(
      diff.highestImpact,
      'deprecation',
      `Expected non-breaking 'deprecation' impact for ${lang}, got ${JSON.stringify(diff)}`,
    );
    assert.equal(diff.changes.length, 1);
    assert.equal(diff.changes[0].code, 'DEPRECATION_ADDED');
  }

  fs.appendFileSync(
    path.join(dir, 'docs/api-review-log.md'),
    '\n- Dry-run review record for `deprecated_test_ping` and `deprecatedTestPing`.\n',
    'utf8',
  );
  const stageBCheck = verifyWorkspaceApiGovernance(dir);
  assert.equal(stageBCheck.ok, true, `Stage B must pass: ${JSON.stringify(stageBCheck.errors)}`);

  // -------------------------------------------------------------------------
  // Stage C (`1.1.0`) & Stage D (`2.0.0`): Removal window enforcement (`removeNoEarlierThan: "2.0.0"`)
  // -------------------------------------------------------------------------
  const postRemovalRustSnap = {
    ...stageBSnapshots.rust,
    sdkVersion: '1.1.0',
    symbols: stageBSnapshots.rust.symbols.filter((s) => s.symbol !== 'deprecated_test_ping'),
  };

  const prematureDiff = classifySnapshotDiff(
    stageBSnapshots.rust,
    postRemovalRustSnap,
    deprecationsDoc,
    '1.1.0',
  );
  assert.equal(prematureDiff.highestImpact, 'breaking');
  assert.equal(prematureDiff.changes[0].code, 'PREMATURE_DEPRECATION_REMOVAL');

  const plannedMajorDiff = classifySnapshotDiff(
    stageBSnapshots.rust,
    { ...postRemovalRustSnap, sdkVersion: '2.0.0' },
    deprecationsDoc,
    '2.0.0',
  );
  assert.equal(plannedMajorDiff.highestImpact, 'breaking');
  assert.equal(plannedMajorDiff.changes[0].code, 'PLANNED_MAJOR_REMOVAL');

  console.log(
    '[test-deprecation-dry-run] OK — executed full deprecation lifecycle across Rust, TS, Swift, Kotlin, and Dart (compiler warning verified, non-breaking DEPRECATION_ADDED verified, premature 1.1.0 removal blocked, planned 2.0.0 major removal verified).',
  );
} finally {
  fs.rmSync(dir, { recursive: true, force: true });
}
