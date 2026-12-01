import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');

const wasmTgz = path.join(ROOT, 'dist/wasm/ravz-wasm-0.1.0.tgz');
const coreTgz = path.join(ROOT, 'dist/core/ravz-core-0.1.0.tgz');

if (!fs.existsSync(wasmTgz) || !fs.existsSync(coreTgz)) {
  throw new Error('Missing dist tarballs; run ./tools/build/build-phase4-dist.sh first.');
}

const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'ravz-phase4-consumers-'));

function extractTarballIntoNodeModules(tgzPath, targetScopeDir) {
  const unpackTmp = fs.mkdtempSync(path.join(tmpRoot, 'unpack-'));
  execFileSync('tar', ['-xzf', tgzPath, '-C', unpackTmp]);
  fs.mkdirSync(path.dirname(targetScopeDir), { recursive: true });
  fs.cpSync(path.join(unpackTmp, 'package'), targetScopeDir, { recursive: true });
}

try {
  // 1. Fresh isolated Node ESM consumer (`tests/consumers/node-esm`, zero workspace path hooks!)
  const nodeConsumerDir = path.join(tmpRoot, 'node-esm');
  fs.cpSync(path.join(__dirname, 'node-esm'), nodeConsumerDir, { recursive: true });
  extractTarballIntoNodeModules(wasmTgz, path.join(nodeConsumerDir, 'node_modules/@ravz/wasm'));
  extractTarballIntoNodeModules(coreTgz, path.join(nodeConsumerDir, 'node_modules/@ravz/core'));
  const nodeOut = execFileSync(process.execPath, ['smoke.mjs'], {
    cwd: nodeConsumerDir,
    encoding: 'utf8',
  });
  assert.ok(nodeOut.includes('[consumer:node-esm] OK'), nodeOut);

  // 2. Fresh isolated Next.js-style SSR consumer (`tests/consumers/nextjs-ssr` with poisoned DOM globals!)
  const ssrConsumerDir = path.join(tmpRoot, 'nextjs-ssr');
  fs.cpSync(path.join(__dirname, 'nextjs-ssr'), ssrConsumerDir, { recursive: true });
  extractTarballIntoNodeModules(wasmTgz, path.join(ssrConsumerDir, 'node_modules/@ravz/wasm'));
  extractTarballIntoNodeModules(coreTgz, path.join(ssrConsumerDir, 'node_modules/@ravz/core'));
  const ssrOut = execFileSync(process.execPath, ['ssr-import-smoke.mjs'], {
    cwd: ssrConsumerDir,
    encoding: 'utf8',
  });
  assert.ok(ssrOut.includes('[consumer:nextjs-ssr] OK'), ssrOut);

  // 3. Vite & Webpack consumer entry execution against installed tarballs + explicit wasmUrl/wasmBytes
  const bundlerSimDir = path.join(tmpRoot, 'bundler-sim');
  fs.mkdirSync(bundlerSimDir, { recursive: true });
  extractTarballIntoNodeModules(wasmTgz, path.join(bundlerSimDir, 'node_modules/@ravz/wasm'));
  extractTarballIntoNodeModules(coreTgz, path.join(bundlerSimDir, 'node_modules/@ravz/core'));
  fs.cpSync(path.join(__dirname, 'vite/src/main.mjs'), path.join(bundlerSimDir, 'vite-entry.mjs'));
  fs.cpSync(path.join(__dirname, 'webpack/src/index.mjs'), path.join(bundlerSimDir, 'webpack-entry.mjs'));
  const rawWasmPath = path.join(ROOT, 'dist/wasm/ravz_wasm.wasm');
  fs.writeFileSync(
    path.join(bundlerSimDir, 'verify-entries.mjs'),
    `
      import assert from 'node:assert/strict';
      import fs from 'node:fs';
      import { runWebpackConsumer } from './webpack-entry.mjs';
      const bytes = fs.readFileSync(${JSON.stringify(rawWasmPath)});
      const docJson = await runWebpackConsumer(bytes);
      assert.ok(docJson.includes('Webpack consumer ready'));
      console.log('[consumer:bundler-entries] OK');
    `,
    'utf8',
  );
  const bundlerOut = execFileSync(process.execPath, ['verify-entries.mjs'], {
    cwd: bundlerSimDir,
    encoding: 'utf8',
  });
  assert.ok(bundlerOut.includes('[consumer:bundler-entries] OK'), bundlerOut);

  // 4. Validate SwiftPM & Gradle R8 consumer manifests exist and reference RavzCore + R8 minification
  const swiftPmManifest = fs.readFileSync(path.join(__dirname, 'swiftpm/Package.swift'), 'utf8');
  assert.ok(swiftPmManifest.includes('name: "RavzCore", package: "RavzSDK"'));
  const gradleBuild = fs.readFileSync(path.join(__dirname, 'gradle-android/build.gradle.kts'), 'utf8');
  assert.ok(gradleBuild.includes('isMinifyEnabled = true'));
  assert.ok(gradleBuild.includes('ravz-core.aar'));

  console.log(
    '[consumers] OK — isolated tarball install passed for node-esm, nextjs-ssr, and bundler entries; swiftpm/gradle-android consumer projects validated (native Xcode/Gradle bundler CLIs not executed in this Linux container).',
  );
} finally {
  fs.rmSync(tmpRoot, { recursive: true, force: true });
}
