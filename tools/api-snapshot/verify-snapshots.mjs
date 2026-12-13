import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { EXTRACTOR_VERSION } from './extractors.mjs';
import { extractAllSnapshots } from './generate-snapshots.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_ROOT = path.resolve(__dirname, '../..');

const FORBIDDEN_THIRD_PARTY_PATTERNS = [
  /\bcom\.sun\.jna\b/,
  /\bRavzUniffiBridge\b/,
  /\bwasm_bindgen\b/,
  /\bserde::/,
  /\btokio::/,
  /\buniffi::/,
];

function parseSemver(v) {
  const m = String(v).match(/^(\d+)\.(\d+)\.(\d+)$/);
  if (!m) throw new Error(`Invalid SemVer '${v}'`);
  return [Number(m[1]), Number(m[2]), Number(m[3])];
}

export function compareSemver(a, b) {
  const pa = parseSemver(a);
  const pb = parseSemver(b);
  for (let i = 0; i < 3; i++) {
    if (pa[i] !== pb[i]) return pa[i] - pb[i];
  }
  return 0;
}

/**
 * Classifies differences between a baseline snapshot and a candidate snapshot (`§12.3`, `§14`).
 */
export function classifySnapshotDiff(
  baselineSnap,
  currentSnap,
  deprecationsDoc = { deprecations: [] },
  targetSdkVersion = currentSnap.sdkVersion,
) {
  if (baselineSnap.extractorVersion !== currentSnap.extractorVersion) {
    return {
      hasDrift: true,
      driftKind: 'TOOLING_DRIFT',
      highestImpact: 'tooling-drift',
      changes: [
        {
          code: 'TOOLING_DRIFT',
          impact: 'tooling-drift',
          symbol: '*',
          detail: `Extractor version changed from ${baselineSnap.extractorVersion} to ${currentSnap.extractorVersion}`,
        },
      ],
    };
  }

  const depMap = new Map();
  for (const d of deprecationsDoc.deprecations ?? []) {
    depMap.set(d.symbol, d);
  }

  const baseBySym = new Map(baselineSnap.symbols.map((s) => [s.symbol, s]));
  const currBySym = new Map(currentSnap.symbols.map((s) => [s.symbol, s]));
  const allNames = [...new Set([...baseBySym.keys(), ...currBySym.keys()])].sort();

  const changes = [];

  for (const name of allNames) {
    const b = baseBySym.get(name);
    const c = currBySym.get(name);

    if (b && !c) {
      if (b.tier === 'stable') {
        const dep = depMap.get(name);
        if (!dep) {
          changes.push({
            code: 'BREAKING_REMOVAL',
            impact: 'breaking',
            symbol: name,
            detail: `Stable symbol '${name}' removed without prior deprecation window`,
          });
        } else if (compareSemver(targetSdkVersion, dep.removeNoEarlierThan) < 0) {
          changes.push({
            code: 'PREMATURE_DEPRECATION_REMOVAL',
            impact: 'breaking',
            symbol: name,
            detail: `Deprecated symbol '${name}' removed at ${targetSdkVersion} before removeNoEarlierThan ${dep.removeNoEarlierThan}`,
          });
        } else {
          changes.push({
            code: 'PLANNED_MAJOR_REMOVAL',
            impact: 'breaking',
            symbol: name,
            detail: `Deprecated symbol '${name}' removed at planned major version ${targetSdkVersion} (>= ${dep.removeNoEarlierThan})`,
          });
        }
      } else {
        changes.push({
          code: 'EXPERIMENTAL_REMOVAL',
          impact: 'experimental-change',
          symbol: name,
          detail: `${b.tier} symbol '${name}' removed`,
        });
      }
      continue;
    }

    if (!b && c) {
      if (c.tier === 'stable') {
        changes.push({
          code: 'ADDITIVE_STABLE',
          impact: 'additive',
          symbol: name,
          detail: `New stable symbol '${name}' added`,
        });
      } else {
        changes.push({
          code: 'EXPERIMENTAL_ADDITION',
          impact: 'experimental-change',
          symbol: name,
          detail: `New ${c.tier} symbol '${name}' added`,
        });
      }
      continue;
    }

    // Both exist — check tier, deprecation, signature, and members
    if (b.tier === 'stable' && c.tier !== 'stable') {
      changes.push({
        code: 'BREAKING_TIER_DOWNGRADE',
        impact: 'breaking',
        symbol: name,
        detail: `Stable symbol '${name}' downgraded to '${c.tier}'`,
      });
      continue;
    }

    if (b.tier !== 'stable' && c.tier === 'stable') {
      changes.push({
        code: 'ADDITIVE_PROMOTION',
        impact: 'additive',
        symbol: name,
        detail: `Symbol '${name}' promoted from '${b.tier}' to 'stable'`,
      });
    }

    const sigChanged = b.signature !== c.signature || b.kind !== c.kind;
    const removedMembers = b.members.filter((m) => !c.members.includes(m));
    const addedMembers = c.members.filter((m) => !b.members.includes(m));

    if (c.tier === 'stable') {
      if (sigChanged || removedMembers.length > 0) {
        changes.push({
          code: 'BREAKING_SIGNATURE_CHANGE',
          impact: 'breaking',
          symbol: name,
          detail: sigChanged
            ? `Signature changed on stable '${name}': '${b.signature}' -> '${c.signature}'`
            : `Members removed/altered on stable '${name}': ${removedMembers.join('; ')}`,
        });
      } else if (addedMembers.length > 0) {
        changes.push({
          code: 'ADDITIVE_MEMBER',
          impact: 'additive',
          symbol: name,
          detail: `Members added to stable '${name}': ${addedMembers.join('; ')}`,
        });
      }

      if (!b.deprecated && c.deprecated) {
        const dep = depMap.get(name);
        if (!dep || !dep.languages.includes(currentSnap.language)) {
          changes.push({
            code: 'MISSING_DEPRECATION_RECORD',
            impact: 'breaking',
            symbol: name,
            detail: `Symbol '${name}' marked deprecated in ${currentSnap.language} source without matching contracts/api/deprecations.json entry`,
          });
        } else {
          changes.push({
            code: 'DEPRECATION_ADDED',
            impact: 'deprecation',
            symbol: name,
            detail: `Stable symbol '${name}' deprecated since ${dep.since} -> replacement '${dep.replacement}' (remove >= ${dep.removeNoEarlierThan})`,
          });
        }
      }
    } else if (
      sigChanged ||
      removedMembers.length > 0 ||
      addedMembers.length > 0 ||
      b.deprecated !== c.deprecated
    ) {
      changes.push({
        code: 'EXPERIMENTAL_MODIFIED',
        impact: 'experimental-change',
        symbol: name,
        detail: `${c.tier} symbol '${name}' modified`,
      });
    }
  }

  const rank = {
    none: 0,
    'experimental-change': 1,
    deprecation: 2,
    additive: 3,
    breaking: 4,
  };
  let highestImpact = 'none';
  for (const ch of changes) {
    if (rank[ch.impact] > rank[highestImpact]) highestImpact = ch.impact;
  }

  return {
    hasDrift: changes.length > 0 || baselineSnap.surfaceSha256 !== currentSnap.surfaceSha256,
    driftKind: changes.length > 0 ? 'API_CHANGE' : 'NONE',
    highestImpact,
    changes,
  };
}

/**
 * Runs all Phase 5 Public API Governance checks on `rootDir` (`§12.1`–`§12.5`, `§14`).
 */
export function verifyWorkspaceApiGovernance(rootDir = DEFAULT_ROOT) {
  const errors = [];
  const { rawSurfaces, snapshots, tiersDoc } = extractAllSnapshots(rootDir);
  const deprecationsDoc = JSON.parse(
    fs.readFileSync(path.join(rootDir, 'contracts/api/deprecations.json'), 'utf8'),
  );
  const reviewLogPath = path.join(rootDir, 'docs/api-review-log.md');
  const reviewLogText = fs.existsSync(reviewLogPath)
    ? fs.readFileSync(reviewLogPath, 'utf8')
    : '';

  // 1. Check TypeScript `.d.ts` external type leakage across `@ravz/core`, `@ravz/web`, and `@ravz/react` (`§12.4`)
  for (const tsLang of ['typescript', 'typescript_web', 'typescript_react']) {
    const rawTs = rawSurfaces[tsLang];
    if (rawTs && rawTs.externalTypeImports.length > 0) {
      for (const imp of rawTs.externalTypeImports) {
        errors.push({
          code: 'THIRD_PARTY_TYPE_LEAK',
          language: tsLang,
          symbol: imp.names.join(',') || imp.specifier,
          detail: `TypeScript declaration '${imp.file}' (${tsLang}) leaks disallowed package/path '${imp.specifier}' into public .d.ts`,
        });
      }
    }
  }

  // 2. Per-language tier completeness, agreement, third-party checks, & internal-in-stable checks
  for (const [lang, raw] of Object.entries(rawSurfaces)) {
    const tierEntries = tiersDoc.surfaces[lang]?.symbols ?? [];
    const registryMap = new Map(tierEntries.map((e) => [e.symbol, e.tier]));
    const extractedNames = new Set(raw.symbols.map((s) => s.symbol));

    // Stale symbols in tiers.json
    for (const regName of registryMap.keys()) {
      if (!extractedNames.has(regName)) {
        errors.push({
          code: 'STALE_TIER_ENTRY',
          language: lang,
          symbol: regName,
          detail: `Symbol '${regName}' in contracts/api/tiers.json (${lang}) does not exist in extracted surface`,
        });
      }
    }

    const internalSymbols = new Set(
      raw.symbols.filter((s) => registryMap.get(s.symbol) === 'internal').map((s) => s.symbol),
    );

    for (const sym of raw.symbols) {
      const regTier = registryMap.get(sym.symbol);

      // 2a. Unannotated public symbol check
      if (!regTier || sym.tier === 'unannotated') {
        errors.push({
          code: 'UNANNOTATED_PUBLIC_SYMBOL',
          language: lang,
          symbol: sym.symbol,
          detail: `Public ${lang} symbol '${sym.symbol}' lacks tier assignment in source or contracts/api/tiers.json`,
        });
        continue;
      }

      if (!lang.startsWith('typescript') && !sym.sourceTier) {
        errors.push({
          code: 'UNANNOTATED_PUBLIC_SYMBOL',
          language: lang,
          symbol: sym.symbol,
          detail: `Public ${lang} symbol '${sym.symbol}' lacks '@tier' annotation in source`,
        });
      }

      // 2b. Agreement between source annotation, runtime manifest, and tiers.json
      if (sym.sourceTier && sym.sourceTier !== regTier) {
        errors.push({
          code: 'TIER_MISMATCH',
          language: lang,
          symbol: sym.symbol,
          detail: `${lang} symbol '${sym.symbol}' has source @tier '${sym.sourceTier}' != tiers.json '${regTier}'`,
        });
      }
      if (sym.manifestTier && sym.manifestTier !== regTier) {
        errors.push({
          code: 'TIER_MISMATCH',
          language: lang,
          symbol: sym.symbol,
          detail: `${lang} symbol '${sym.symbol}' has runtime EXPORT_MANIFEST tier '${sym.manifestTier}' != tiers.json '${regTier}'`,
        });
      }
      if (lang === 'rust' && !sym.manifestTier) {
        errors.push({
          code: 'TIER_MISMATCH',
          language: 'rust',
          symbol: sym.symbol,
          detail: `Rust symbol '${sym.symbol}' is missing from ravz_api::EXPORT_MANIFEST`,
        });
      }

      // 2c. Third-party / raw FFI bridge leak in signatures or members (`§12.4`)
      const combinedSigText = [sym.signature, ...sym.members].join('\n');
      for (const pat of FORBIDDEN_THIRD_PARTY_PATTERNS) {
        if (pat.test(combinedSigText)) {
          errors.push({
            code: 'THIRD_PARTY_TYPE_LEAK',
            language: lang,
            symbol: sym.symbol,
            detail: `${lang} symbol '${sym.symbol}' leaks forbidden third-party/bridge type matching ${pat}`,
          });
        }
      }

      // 2d. Internal type referenced in stable signature (`§12.4`)
      if (regTier === 'stable') {
        for (const intName of internalSymbols) {
          const wordRe = new RegExp(`\\b${intName}\\b`);
          if (wordRe.test(combinedSigText)) {
            errors.push({
              code: 'INTERNAL_TYPE_IN_STABLE_SIG',
              language: lang,
              symbol: sym.symbol,
              detail: `Stable ${lang} symbol '${sym.symbol}' exposes internal symbol '${intName}' in its public signature`,
            });
          }
        }
      }
    }

    // 3. Snapshot drift & review-log check against committed snapshot (`§12.3`, `§12.5`)
    const snapPath = path.join(
      rootDir,
      `contracts/api/snapshots/${lang}/public-api.snapshot.json`,
    );
    if (!fs.existsSync(snapPath)) {
      errors.push({
        code: 'MISSING_SNAPSHOT',
        language: lang,
        symbol: '*',
        detail: `Missing committed snapshot ${snapPath}`,
      });
      continue;
    }

    const committedSnap = JSON.parse(fs.readFileSync(snapPath, 'utf8'));
    const liveSnap = snapshots[lang];
    const diff = classifySnapshotDiff(
      committedSnap,
      liveSnap,
      deprecationsDoc,
      tiersDoc.sdkVersion,
    );

    if (diff.hasDrift) {
      for (const ch of diff.changes) {
        errors.push({
          code: ch.code,
          language: lang,
          symbol: ch.symbol,
          detail: `[${diff.driftKind}] ${ch.detail}`,
        });
        // Any stable change ALSO requires an explicit review log entry in docs/api-review-log.md (`§12.5`)
        if (
          (ch.impact === 'breaking' || ch.impact === 'additive' || ch.impact === 'deprecation') &&
          ch.symbol !== '*' &&
          !reviewLogText.includes(`\`${ch.symbol}\``)
        ) {
          errors.push({
            code: 'MISSING_REVIEW_LOG_ENTRY',
            language: lang,
            symbol: ch.symbol,
            detail: `Unreviewed stable API change on '${ch.symbol}' lacks a review record in docs/api-review-log.md`,
          });
        }
      }
    }
  }

  // 4. Verify every active entry in contracts/api/deprecations.json is actually marked deprecated in snapshots
  for (const dep of deprecationsDoc.deprecations ?? []) {
    for (const lang of dep.languages) {
      const sym = snapshots[lang]?.symbols.find((s) => s.symbol === dep.symbol);
      if (!sym || !sym.deprecated) {
        errors.push({
          code: 'UNSYNCED_DEPRECATION_SOURCE',
          language: lang,
          symbol: dep.symbol,
          detail: `deprecations.json lists '${dep.symbol}' for ${lang}, but ${lang} source lacks native deprecation attribute`,
        });
      }
    }
  }

  return {
    ok: errors.length === 0,
    extractorVersion: EXTRACTOR_VERSION,
    errors,
    snapshots,
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const result = verifyWorkspaceApiGovernance(DEFAULT_ROOT);
  if (!result.ok) {
    console.error(`[api-snapshot] FAILED with ${result.errors.length} governance violation(s):`);
    for (const err of result.errors) {
      console.error(`  - [${err.code}] (${err.language} :: ${err.symbol}): ${err.detail}`);
    }
    process.exit(1);
  }
  const counts = Object.entries(result.snapshots)
    .map(([lang, s]) => {
      const st = s.symbols.filter((x) => x.tier === 'stable').length;
      const ex = s.symbols.filter((x) => x.tier === 'experimental').length;
      const int = s.symbols.filter((x) => x.tier === 'internal').length;
      return `${lang}(stable=${st},exp=${ex},int=${int})`;
    })
    .join(', ');
  console.log(
    `[api-snapshot] OK — zero drift, 100% tier agreement, zero third-party/internal leaks across 5 surfaces: ${counts}`,
  );
}
