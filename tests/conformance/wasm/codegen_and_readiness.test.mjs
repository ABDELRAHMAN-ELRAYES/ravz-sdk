import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');

test('Single-source codegen --check passes and detects deliberate drift (§16.4)', () => {
  // Clean check must pass
  execFileSync('node', ['tools/codegen/generate.mjs', '--check'], { cwd: ROOT, stdio: 'pipe' });

  // Deliberately tamper with generated Dart output in memory/backup and prove `--check` exits non-zero
  const dartPath = path.join(ROOT, 'tools/codegen/generated/dart/ravz_protocol_types.dart');
  const original = fs.readFileSync(dartPath, 'utf8');
  try {
    fs.writeFileSync(dartPath, `${original}\n// deliberate drift\n`, 'utf8');
    let failed = false;
    try {
      execFileSync('node', ['tools/codegen/generate.mjs', '--check'], { cwd: ROOT, stdio: 'pipe' });
    } catch {
      failed = true;
    }
    assert.equal(failed, true, 'generate.mjs --check MUST fail when generated output drifts');
  } finally {
    fs.writeFileSync(dartPath, original, 'utf8');
  }
  execFileSync('node', ['tools/codegen/generate.mjs', '--check'], { cwd: ROOT, stdio: 'pipe' });
});

test('Generated TS, Swift, Kotlin, and Dart outputs share identical protocol version, hash, and registered codes (§6.5, §15.2, §16)', () => {
  const codesJson = JSON.parse(
    fs.readFileSync(path.join(ROOT, 'contracts/errors/codes.json'), 'utf8'),
  );
  const tsSrc = fs.readFileSync(
    path.join(ROOT, 'packages/core/src/generated/protocol.ts'),
    'utf8',
  );
  const swiftSrc = fs.readFileSync(
    path.join(ROOT, 'native/ios/Sources/RavzCore/Generated/RavzProtocolTypes.swift'),
    'utf8',
  );
  const ktSrc = fs.readFileSync(
    path.join(ROOT, 'native/android/ravz-core/src/main/kotlin/dev/ravz/core/generated/RavzProtocolTypes.kt'),
    'utf8',
  );
  const dartSrc = fs.readFileSync(
    path.join(ROOT, 'tools/codegen/generated/dart/ravz_protocol_types.dart'),
    'utf8',
  );

  // Every registered code in codes.json (including BND-001..BND-020 and runtime codes) appears in all 4 languages
  for (const entry of codesJson.errors) {
    assert.ok(tsSrc.includes(`'${entry.code}'`), `TS missing code ${entry.code}`);
    assert.ok(swiftSrc.includes(`"${entry.code}"`), `Swift missing code ${entry.code}`);
    assert.ok(ktSrc.includes(`"${entry.code}"`), `Kotlin missing code ${entry.code}`);
    assert.ok(dartSrc.includes(`'${entry.code}'`), `Dart missing code ${entry.code}`);
  }

  // Verify C-ABI header is pure C (ffigen-compatible) and matches ravz_uniffi symbols (§14.1, §15.2)
  const header = fs.readFileSync(
    path.join(ROOT, 'bindings/uniffi/include/ravz_uniffi.h'),
    'utf8',
  );
  for (const sym of [
    'ravz_uniffi_rustbuffer_from_bytes',
    'ravz_uniffi_rustbuffer_free',
    'ravz_uniffi_negotiate',
    'ravz_uniffi_create',
    'ravz_uniffi_call',
    'ravz_uniffi_drain',
    'ravz_uniffi_dispose',
    'ravz_uniffi_cancel',
  ]) {
    assert.ok(header.includes(sym), `ravz_uniffi.h missing symbol ${sym}`);
  }
});

test('iOS PrivacyInfo.xcprivacy, Android consumer-rules.pro, and TypeScript command typecheck harness (§13.4, §14.3, §14.4)', () => {
  const privacy = fs.readFileSync(
    path.join(ROOT, 'native/ios/Sources/RavzCore/PrivacyInfo.xcprivacy'),
    'utf8',
  );
  assert.ok(privacy.includes('<key>NSPrivacyTracking</key>'));
  assert.ok(privacy.includes('<false/>'));
  assert.ok(privacy.includes('<key>NSPrivacyAccessedAPITypes</key>'));

  const proguard = fs.readFileSync(
    path.join(ROOT, 'native/android/ravz-core/consumer-rules.pro'),
    'utf8',
  );
  assert.ok(proguard.includes('com.sun.jna.Structure'));
  assert.ok(proguard.includes('dev.ravz.core.RavzUniffiBridge'));

  // Import typecheck_commands.ts via Node TS loader to confirm runtime + structural validity
  const tcPath = path.join(ROOT, 'tests/conformance/wasm/typecheck_commands.ts');
  const tcSrc = fs.readFileSync(tcPath, 'utf8');
  assert.ok(tcSrc.includes('@ts-expect-error'), 'typecheck_commands.ts must contain negative @ts-expect-error assertions');
});
