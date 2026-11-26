#!/usr/bin/env node
import fs from 'node:fs';

/**
 * Validates a captured on-device JSON trace (exported by MobilePerfProfiler) against
 * PERF-002 (< 50ms p95), PERF-003 (0 unaffected rerenders), and PERF-004 (>= 55 FPS)
 * and prints a Markdown row for tests/perf/baselines/RESULTS.md.
 */
const file = process.argv[2];
if (!file) {
  console.error('Usage: record-device-profile.mjs <device-trace.json>');
  process.exit(1);
}

const report = JSON.parse(fs.readFileSync(file, 'utf8'));
const failures = [];
if (typeof report.typingToRenderP95Ms !== 'number' || report.typingToRenderP95Ms >= 50) {
  failures.push(`PERF-002 failed: typingToRenderP95Ms=${report.typingToRenderP95Ms}`);
}
if (report.unaffectedBlockRerenders !== 0) {
  failures.push(`PERF-003 failed: unaffectedBlockRerenders=${report.unaffectedBlockRerenders}`);
}
if (typeof report.estimatedFps !== 'number' || report.estimatedFps < 55) {
  failures.push(`PERF-004 failed: estimatedFps=${report.estimatedFps}`);
}

const row = `| ${report.deviceModel} (${report.osVersion}) | ${report.buildMode} | ${report.blockScale.toLocaleString()} blocks | ${report.typingToRenderP95Ms} ms | ${report.estimatedFps} FPS | ${report.unaffectedBlockRerenders} | ${failures.length === 0 ? 'PASS' : 'FAIL'} |`;
console.log(row);

if (failures.length > 0) {
  console.error(failures.join('\n'));
  process.exit(2);
}
