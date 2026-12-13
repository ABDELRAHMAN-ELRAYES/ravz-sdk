import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  computeSurfaceSha256,
  EXTRACTOR_VERSION,
  extractDartSurface,
  extractKotlinSurface,
  extractRustSurface,
  extractSwiftSurface,
  extractTypeScriptReactSurface,
  extractTypeScriptSurface,
  extractTypeScriptWebSurface,
} from './extractors.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_ROOT = path.resolve(__dirname, '../..');

const EXPERIMENTAL_TS_SYMBOLS = new Set([
  'createExtensionHandlerCallbacks',
  'CoreHostCallbacks',
  'CoreLeakDiagnosticsHooks',
  'ExtensionCommandContext',
  'ExtensionCommandHandlerOutcome',
  'ExtensionCommitEvent',
  'ExtensionDecorationItem',
  'ExtensionDecorationsRequest',
  'ExtensionHandlerPort',
  'ExtensionProposedOp',
  'CommitLogEntry',
  'DocumentStoragePort',
  'StoredDocumentSnapshot',
]);

function normalizeSnapshotSymbol(s) {
  return {
    symbol: s.symbol,
    kind: s.kind,
    tier: s.tier,
    deprecated: Boolean(s.deprecated),
    deprecationNote: s.deprecationNote ?? null,
    signature: s.signature,
    members: s.members,
  };
}

export function bootstrapTiersJson(rootDir = DEFAULT_ROOT) {
  const rust = extractRustSurface(rootDir);
  const tsRaw = extractTypeScriptSurface(rootDir, null);
  const tsWebRaw = extractTypeScriptWebSurface(rootDir, null);
  const tsReactRaw = extractTypeScriptReactSurface(rootDir, null);
  const swift = extractSwiftSurface(rootDir);
  const kotlin = extractKotlinSurface(rootDir);
  const dart = extractDartSurface(rootDir);

  const tsSymbols = tsRaw.symbols.map((s) => ({
    symbol: s.symbol,
    kind: s.kind,
    tier:
      s.manifestTier ??
      s.sourceTier ??
      (EXPERIMENTAL_TS_SYMBOLS.has(s.symbol) ? 'experimental' : 'stable'),
  }));

  const tsWebSymbols = tsWebRaw.symbols.map((s) => ({
    symbol: s.symbol,
    kind: s.kind,
    tier: s.manifestTier ?? s.sourceTier ?? 'experimental',
  }));

  const tsReactSymbols = tsReactRaw.symbols.map((s) => ({
    symbol: s.symbol,
    kind: s.kind,
    tier: s.manifestTier ?? s.sourceTier ?? 'experimental',
  }));

  const tiersDoc = {
    contractVersion: 1,
    sdkVersion: '0.1.0',
    freezeStatus: 'freeze-candidate',
    surfaces: {
      rust: {
        package: 'ravz-api',
        entrypoint: 'crates/ravz-api/src/lib.rs',
        symbols: rust.symbols.map((s) => ({ symbol: s.symbol, kind: s.kind, tier: s.tier })),
      },
      typescript: {
        package: '@ravz/core',
        entrypoint: 'packages/core/src/index.ts',
        symbols: tsSymbols,
      },
      typescript_web: {
        package: '@ravz/web',
        entrypoint: 'packages/web/src/index.ts',
        symbols: tsWebSymbols,
      },
      typescript_react: {
        package: '@ravz/react',
        entrypoint: 'packages/react/src/index.ts',
        symbols: tsReactSymbols,
      },
      swift: {
        package: 'RavzCore',
        entrypoint: 'native/ios/Sources/RavzCore/RavzCore.swift',
        symbols: swift.symbols.map((s) => ({ symbol: s.symbol, kind: s.kind, tier: s.tier })),
      },
      kotlin: {
        package: 'dev.ravz.core',
        entrypoint: 'native/android/ravz-core/src/main/kotlin/dev/ravz/core/RavzEditor.kt',
        symbols: kotlin.symbols.map((s) => ({ symbol: s.symbol, kind: s.kind, tier: s.tier })),
      },
      dart: {
        package: 'ravz_protocol_types',
        entrypoint: 'tools/codegen/generated/dart/ravz_protocol_types.dart',
        note: 'Default-D2: generated Dart boundary protocol types; full Flutter FFI runtime lands in Phase 9.',
        symbols: dart.symbols.map((s) => ({ symbol: s.symbol, kind: s.kind, tier: s.tier })),
      },
    },
  };

  const outPath = path.join(rootDir, 'contracts/api/tiers.json');
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, JSON.stringify(tiersDoc, null, 2) + '\n', 'utf8');
  return tiersDoc;
}

export function extractAllSnapshots(rootDir = DEFAULT_ROOT) {
  const tiersPath = path.join(rootDir, 'contracts/api/tiers.json');
  const tiersDoc = JSON.parse(fs.readFileSync(tiersPath, 'utf8'));
  const tsLookup = new Map(
    tiersDoc.surfaces.typescript.symbols.map((s) => [s.symbol, s.tier]),
  );
  const tsWebLookup = tiersDoc.surfaces.typescript_web
    ? new Map(tiersDoc.surfaces.typescript_web.symbols.map((s) => [s.symbol, s.tier]))
    : null;
  const tsReactLookup = tiersDoc.surfaces.typescript_react
    ? new Map(tiersDoc.surfaces.typescript_react.symbols.map((s) => [s.symbol, s.tier]))
    : null;

  const rawSurfaces = {
    rust: extractRustSurface(rootDir),
    typescript: extractTypeScriptSurface(rootDir, tsLookup),
    ...(tiersDoc.surfaces.typescript_web
      ? { typescript_web: extractTypeScriptWebSurface(rootDir, tsWebLookup) }
      : {}),
    ...(tiersDoc.surfaces.typescript_react
      ? { typescript_react: extractTypeScriptReactSurface(rootDir, tsReactLookup) }
      : {}),
    swift: extractSwiftSurface(rootDir),
    kotlin: extractKotlinSurface(rootDir),
    dart: extractDartSurface(rootDir),
  };

  const snapshots = {};
  for (const [lang, raw] of Object.entries(rawSurfaces)) {
    const normalized = raw.symbols.map(normalizeSnapshotSymbol);
    snapshots[lang] = {
      generatedBy: 'tools/api-snapshot/generate-snapshots.mjs',
      extractorVersion: EXTRACTOR_VERSION,
      language: lang,
      package: raw.package,
      sdkVersion: tiersDoc.sdkVersion,
      surfaceSha256: computeSurfaceSha256(normalized),
      symbols: normalized,
    };
  }
  return { rawSurfaces, snapshots, tiersDoc };
}

export function writeSnapshots(rootDir = DEFAULT_ROOT) {
  const { snapshots } = extractAllSnapshots(rootDir);
  for (const [lang, snap] of Object.entries(snapshots)) {
    const outPath = path.join(rootDir, `contracts/api/snapshots/${lang}/public-api.snapshot.json`);
    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    fs.writeFileSync(outPath, JSON.stringify(snap, null, 2) + '\n', 'utf8');
  }
  return snapshots;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.includes('--bootstrap-tiers')) {
    bootstrapTiersJson(DEFAULT_ROOT);
    console.log('[api-snapshot] Wrote contracts/api/tiers.json');
  }
  const snaps = writeSnapshots(DEFAULT_ROOT);
  const summary = Object.entries(snaps)
    .map(([lang, s]) => `${lang}:${s.symbols.length}`)
    .join(', ');
  console.log(`[api-snapshot] Generated ${Object.keys(snaps).length} public-api snapshots (${summary}).`);
}
