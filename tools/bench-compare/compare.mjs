import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const DEFAULT_BASELINE = path.join(ROOT, 'tests/perf/baselines/phase0-wasm-baseline.json');

export function compareWorkloads(baseline, candidate, maxRegressionPct = 20) {
  const rows = [];
  const regressions = [];
  const baseWorkloads = baseline.workloads || {};
  const candWorkloads = candidate.workloads || {};

  for (const [name, baseStats] of Object.entries(baseWorkloads)) {
    const candStats = candWorkloads[name];
    if (!candStats) continue;
    for (const metric of ['p50_ms', 'p95_ms']) {
      const bVal = baseStats[metric];
      const cVal = candStats[metric];
      if (typeof bVal !== 'number' || typeof cVal !== 'number' || bVal <= 0) continue;
      const deltaPct = ((cVal - bVal) / bVal) * 100;
      rows.push({
        workload: name,
        metric,
        baselineMs: bVal,
        candidateMs: cVal,
        deltaPct: Number(deltaPct.toFixed(2)),
      });
      // Ignore sub-0.05ms micro-jitter noise floor when checking percentage threshold
      if (deltaPct > maxRegressionPct && cVal - bVal > 0.05) {
        regressions.push(`${name}.${metric}: ${bVal}ms -> ${cVal}ms (+${deltaPct.toFixed(1)}% > ${maxRegressionPct}%)`);
      }
    }
  }
  return { rows, regressions };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const argv = process.argv.slice(2);
  const baseIdx = argv.indexOf('--baseline');
  const candIdx = argv.indexOf('--candidate');
  const threshIdx = argv.indexOf('--max-regression-pct');
  const failOnRegression = argv.includes('--fail-on-regression');

  const basePath = baseIdx !== -1 ? path.resolve(argv[baseIdx + 1]) : DEFAULT_BASELINE;
  const candPath = candIdx !== -1 ? path.resolve(argv[candIdx + 1]) : basePath;
  const maxPct = threshIdx !== -1 ? Number(argv[threshIdx + 1]) : 20;

  // Negative self-test: synthetic 2x regression MUST be flagged
  const neg = compareWorkloads(
    { workloads: { W_test: { p50_ms: 1.0, p95_ms: 2.0 } } },
    { workloads: { W_test: { p50_ms: 2.5, p95_ms: 4.5 } } },
    20,
  );
  assert.equal(neg.regressions.length, 2, 'bench-compare self-test must detect synthetic regressions');

  const baseline = JSON.parse(fs.readFileSync(basePath, 'utf8'));
  const candidate = JSON.parse(fs.readFileSync(candPath, 'utf8'));
  const { rows, regressions } = compareWorkloads(baseline, candidate, maxPct);

  console.log(`[bench-compare] Compared ${rows.length} metrics (threshold: +${maxPct}%):`);
  for (const r of rows) {
    const sign = r.deltaPct >= 0 ? '+' : '';
    console.log(`  ${r.workload} ${r.metric}: ${r.baselineMs}ms -> ${r.candidateMs}ms (${sign}${r.deltaPct}%)`);
  }

  if (regressions.length > 0) {
    console.error('[bench-compare] REGRESSIONS DETECTED:\n  ' + regressions.join('\n  '));
    if (failOnRegression) {
      process.exit(1);
    }
  } else {
    console.log('[bench-compare] OK — zero regressions beyond threshold.');
  }
}
