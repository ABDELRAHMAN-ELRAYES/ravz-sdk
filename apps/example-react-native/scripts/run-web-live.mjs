import { execSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const APP_DIR = path.resolve(__dirname, '..');
const ROOT_DIR = path.resolve(APP_DIR, '../../../examples');

const wasmSrc = path.join(ROOT_DIR, 'packages/react/wasm/ravz_ffi.wasm');
const wasmDest = path.join(APP_DIR, 'public/ravz_ffi.wasm');
fs.mkdirSync(path.dirname(wasmDest), { recursive: true });
fs.copyFileSync(wasmSrc, wasmDest);

const webPkgTarball = path.join(ROOT_DIR, 'target/release-pkg/ravz-react-0.1.0.tgz');
const rnPkgTarball = path.join(ROOT_DIR, 'target/release-pkg/ravz-react-native-0.1.0.tgz');
if (fs.existsSync(webPkgTarball) && fs.existsSync(rnPkgTarball)) {
  const pkgJsonPath = path.join(APP_DIR, 'package.json');
  const pkg = JSON.parse(fs.readFileSync(pkgJsonPath, 'utf8'));
  if (!pkg.dependencies['@ravz/react']) {
    execSync(`npm install --offline --no-audit --no-fund --legacy-peer-deps "${webPkgTarball}" "${rnPkgTarball}"`, {
      cwd: APP_DIR,
      stdio: 'inherit',
    });
  }
}

const expo = spawn('npx', ['expo', 'start', '--web'], {
  cwd: APP_DIR,
  stdio: 'inherit',
  shell: process.platform === 'win32',
});

let shuttingDown = false;
function cleanup(code = 0) {
  if (shuttingDown) return;
  shuttingDown = true;
  if (!expo.killed) expo.kill('SIGTERM');
  process.exit(code);
}

process.on('SIGINT', () => cleanup(0));
process.on('SIGTERM', () => cleanup(0));
expo.on('exit', (code) => cleanup(code ?? 0));
