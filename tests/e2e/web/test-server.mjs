import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = path.resolve(__dirname, '../../..');

const CACHE_DEPS = path.join(ROOT, '.cache/web-test-deps/node_modules');
const APPS_DIST = path.join(ROOT, '.cache/apps-dist');

function findTsc() {
  const candidate = path.join(process.env.HOME || '', '.local/share/pnpm/tsc');
  if (fs.existsSync(candidate)) return candidate;
  return 'tsc';
}

export function ensureAppsCompiled() {
  const tscBin = findTsc();
  fs.mkdirSync(APPS_DIST, { recursive: true });
  for (const [name, srcFile] of [
    ['example-react-composable', path.join(ROOT, 'apps/example-react-composable/src/index.ts')],
    ['playground-vanilla', path.join(ROOT, 'apps/playground-web/src/vanilla.ts')],
  ]) {
    const outDir = path.join(APPS_DIST, name);
    fs.rmSync(outDir, { recursive: true, force: true });
    fs.mkdirSync(outDir, { recursive: true });
    const tmpTsconfig = path.join(outDir, 'tsconfig.emit.json');
    fs.writeFileSync(
      tmpTsconfig,
      JSON.stringify(
        {
          compilerOptions: {
            target: 'ES2022',
            lib: ['ES2022', 'DOM', 'DOM.Iterable'],
            module: 'ES2022',
            moduleResolution: 'node',
            strict: true,
            exactOptionalPropertyTypes: true,
            noUncheckedIndexedAccess: true,
            skipLibCheck: true,
            outDir,
            baseUrl: ROOT,
            paths: {
              '@ravz/core': ['packages/core/dist/index.d.ts'],
              '@ravz/web': ['packages/web/dist/index.d.ts'],
              '@ravz/react': ['packages/react/dist/index.d.ts'],
            },
          },
          files:
            name === 'example-react-composable'
              ? [srcFile, path.join(ROOT, 'packages/react/src/internal/react-peer-ambient.d.ts')]
              : [srcFile],
        },
        null,
        2,
      ),
    );
    execFileSync(tscBin, ['-p', tmpTsconfig], { cwd: ROOT, stdio: 'pipe' });
  }
}

function buildBrowserCjsShim(kind) {
  if (kind === 'scheduler') {
    const code = fs.readFileSync(path.join(CACHE_DEPS, 'scheduler/cjs/scheduler.development.js'), 'utf8');
    return `const process = { env: { NODE_ENV: 'development' } };\nconst module = { exports: {} };\nconst exports = module.exports;\n${code}\nexport default module.exports;\n`;
  }
  if (kind === 'react') {
    const code = fs.readFileSync(path.join(CACHE_DEPS, 'react/cjs/react.development.js'), 'utf8');
    return [
      `const process = { env: { NODE_ENV: 'development' } };`,
      `const module = { exports: {} };`,
      `const exports = module.exports;`,
      code,
      `const R = module.exports;`,
      `export default R;`,
      `export const {`,
      `  Children, Component, Fragment, Profiler, PureComponent, StrictMode, Suspense,`,
      `  cloneElement, createContext, createElement, createRef, forwardRef, isValidElement,`,
      `  lazy, memo, startTransition, useCallback, useContext, useDebugValue, useDeferredValue,`,
      `  useEffect, useId, useImperativeHandle, useInsertionEffect, useLayoutEffect, useMemo,`,
      `  useReducer, useRef, useState, useSyncExternalStore, useTransition, version`,
      `} = R;`,
    ].join('\n');
  }
  if (kind === 'react-dom') {
    const code = fs.readFileSync(path.join(CACHE_DEPS, 'react-dom/cjs/react-dom.development.js'), 'utf8');
    return [
      `import ReactDefault from '/__deps__/react.js';`,
      `const process = { env: { NODE_ENV: 'development' } };`,
      `const module = { exports: {} };`,
      `const exports = module.exports;`,
      `function require(id) { if (id === 'react') return ReactDefault; throw new Error('Unexpected require: ' + id); }`,
      code,
      `const RD = module.exports;`,
      `export default RD;`,
      `export const { createPortal, flushSync, preconnect, prefetchDNS, preinit, preinitModule, preload, preloadModule, version } = RD;`,
    ].join('\n');
  }
  if (kind === 'react-dom-client') {
    const code = fs.readFileSync(path.join(CACHE_DEPS, 'react-dom/cjs/react-dom-client.development.js'), 'utf8');
    return [
      `import ReactDefault from '/__deps__/react.js';`,
      `import ReactDomDefault from '/__deps__/react-dom.js';`,
      `import SchedulerDefault from '/__deps__/scheduler.js';`,
      `const process = { env: { NODE_ENV: 'development' } };`,
      `const module = { exports: {} };`,
      `const exports = module.exports;`,
      `function require(id) {`,
      `  if (id === 'react') return ReactDefault;`,
      `  if (id === 'react-dom') return ReactDomDefault;`,
      `  if (id === 'scheduler') return SchedulerDefault;`,
      `  throw new Error('Unexpected require: ' + id);`,
      `}`,
      code,
      `const RDC = module.exports;`,
      `export default RDC;`,
      `export const { createRoot, hydrateRoot, version } = RDC;`,
    ].join('\n');
  }
  throw new Error(`Unknown shim kind: ${kind}`);
}

const IMPORT_REWRITE_MAP = new Map([
  ['@ravz/wasm', '/packages/wasm/dist/index.js'],
  ['@ravz/core', '/packages/core/dist/index.js'],
  ['@ravz/web', '/packages/web/dist/index.js'],
  ['@ravz/web/testing', '/packages/web/dist/testing/index.js'],
  ['@ravz/react', '/packages/react/dist/index.js'],
  ['@ravz/react/testing', '/packages/react/dist/testing/index.js'],
  ['@ravz/tokens', '/packages/tokens/dist/index.js'],
  ['@ravz/icons', '/packages/icons/dist/index.js'],
  ['@ravz/react-kit', '/packages/react-kit/dist/index.js'],
  ['@ravz/testing', '/packages/testing/dist/index.js'],
  ['react', '/__deps__/react.js'],
  ['react-dom', '/__deps__/react-dom.js'],
  ['react-dom/client', '/__deps__/react-dom-client.js'],
  ['fast-check', '/__deps__/fast-check/lib/esm/fast-check.js'],
  ['pure-rand', '/__deps__/pure-rand/lib/esm/pure-rand.js'],
]);

function rewriteBareImports(source) {
  return source.replace(/(from\s+["'])([^"']+)(["'])/g, (m, p1, spec, p3) => {
    const mapped = IMPORT_REWRITE_MAP.get(spec);
    return mapped ? `${p1}${mapped}${p3}` : m;
  });
}

function contentTypeFor(filePath) {
  if (filePath.endsWith('.js') || filePath.endsWith('.mjs')) return 'application/javascript; charset=utf-8';
  if (filePath.endsWith('.css')) return 'text/css; charset=utf-8';
  if (filePath.endsWith('.wasm')) return 'application/wasm';
  if (filePath.endsWith('.json')) return 'application/json; charset=utf-8';
  if (filePath.endsWith('.html')) return 'text/html; charset=utf-8';
  return 'application/octet-stream';
}

export async function startWebTestServer(options = {}) {
  ensureAppsCompiled();
  const cjsShims = {
    '/__deps__/scheduler.js': buildBrowserCjsShim('scheduler'),
    '/__deps__/react.js': buildBrowserCjsShim('react'),
    '/__deps__/react-dom.js': buildBrowserCjsShim('react-dom'),
    '/__deps__/react-dom-client.js': buildBrowserCjsShim('react-dom-client'),
  };

  const extraRoutes = options.routes ?? {};

  const server = http.createServer((req, res) => {
    const reqUrl = new URL(req.url || '/', 'http://127.0.0.1');
    const pathname = reqUrl.pathname;
    const strictCsp = reqUrl.searchParams.get('strictCsp');

    if (strictCsp === '1') {
      res.setHeader(
        'Content-Security-Policy',
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'none'; img-src 'self' data: https:; connect-src 'self'; object-src 'none'; base-uri 'none'; require-trusted-types-for 'script'",
      );
    } else if (strictCsp === 'kit') {
      res.setHeader(
        'Content-Security-Policy',
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob: https:; connect-src 'self'; object-src 'none'; base-uri 'none'; require-trusted-types-for 'script'",
      );
    }

    if (Object.prototype.hasOwnProperty.call(extraRoutes, pathname)) {
      const route = extraRoutes[pathname];
      const payload = typeof route === 'function' ? route(reqUrl) : route;
      res.writeHead(200, { 'Content-Type': payload.contentType || 'text/html; charset=utf-8' });
      res.end(payload.body);
      return;
    }

    if (Object.prototype.hasOwnProperty.call(cjsShims, pathname)) {
      res.writeHead(200, { 'Content-Type': 'application/javascript; charset=utf-8' });
      res.end(cjsShims[pathname]);
      return;
    }

    if (pathname === '/__deps__/axe.min.js') {
      res.writeHead(200, { 'Content-Type': 'application/javascript; charset=utf-8' });
      res.end(fs.readFileSync(path.join(CACHE_DEPS, 'axe-core/axe.min.js')));
      return;
    }

    if (pathname.startsWith('/__deps__/fast-check/') || pathname.startsWith('/__deps__/pure-rand/')) {
      const rel = pathname.slice('/__deps__/'.length);
      const target = path.resolve(CACHE_DEPS, rel);
      if (target.startsWith(CACHE_DEPS) && fs.existsSync(target) && fs.statSync(target).isFile()) {
        res.writeHead(200, { 'Content-Type': 'application/javascript; charset=utf-8' });
        res.end(rewriteBareImports(fs.readFileSync(target, 'utf8')));
        return;
      }
    }

    if (pathname === '/wasm/ravz_wasm.wasm') {
      res.writeHead(200, { 'Content-Type': 'application/wasm' });
      res.end(fs.readFileSync(path.join(ROOT, 'packages/wasm/wasm/ravz_wasm.wasm')));
      return;
    }

    if (pathname === '/harness/blank.html' || pathname === '/harness/iframe-host.html') {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(
        '<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Ravz Harness</title></head><body><div id="app"></div></body></html>',
      );
      return;
    }

    if (pathname === '/harness/a11y-host.html') {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(
        '<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Ravz A11y Harness</title><script src="/__deps__/axe.min.js"></script></head><body><div id="app"></div></body></html>',
      );
      return;
    }

    if (pathname === '/harness/react-kit.html') {
      const noCss = reqUrl.searchParams.get('noCss') === '1';
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(
        `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Ravz React Kit Harness</title>${noCss ? '' : '<link rel="stylesheet" href="/packages/react-kit/dist/styles.css">'}<script src="/__deps__/axe.min.js"></script></head><body><main id="app"></main></body></html>`,
      );
      return;
    }

    if (pathname.startsWith('/packages/')) {
      const target = path.resolve(ROOT, pathname.slice(1));
      if (target.startsWith(path.join(ROOT, 'packages')) && fs.existsSync(target) && fs.statSync(target).isFile()) {
        res.writeHead(200, { 'Content-Type': contentTypeFor(target) });
        if (target.endsWith('.js')) {
          res.end(rewriteBareImports(fs.readFileSync(target, 'utf8')));
        } else {
          res.end(fs.readFileSync(target));
        }
        return;
      }
    }

    if (pathname.startsWith('/apps-dist/')) {
      const rel = pathname.slice('/apps-dist/'.length);
      const target = path.resolve(APPS_DIST, rel);
      if (target.startsWith(APPS_DIST) && fs.existsSync(target) && fs.statSync(target).isFile()) {
        res.writeHead(200, { 'Content-Type': contentTypeFor(target) });
        res.end(rewriteBareImports(fs.readFileSync(target, 'utf8')));
        return;
      }
    }

    if (pathname.startsWith('/tests/')) {
      const target = path.resolve(ROOT, pathname.slice(1));
      if (target.startsWith(path.join(ROOT, 'tests')) && fs.existsSync(target) && fs.statSync(target).isFile()) {
        res.writeHead(200, { 'Content-Type': contentTypeFor(target) });
        if (target.endsWith('.js') || target.endsWith('.mjs')) {
          res.end(rewriteBareImports(fs.readFileSync(target, 'utf8')));
        } else {
          res.end(fs.readFileSync(target));
        }
        return;
      }
    }

    res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
    res.end(`Not found: ${pathname}`);
  });

  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const address = server.address();
  const baseUrl = `http://127.0.0.1:${address.port}`;

  return {
    baseUrl,
    async close() {
      await new Promise((resolve) => server.close(resolve));
    },
  };
}

export async function loadPlaywright() {
  const req = createRequire(import.meta.url);
  return req(path.join(CACHE_DEPS, 'playwright'));
}
