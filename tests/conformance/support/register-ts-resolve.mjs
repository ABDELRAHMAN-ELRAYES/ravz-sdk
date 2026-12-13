import fs from 'node:fs';
import { registerHooks } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');

function resolveReactPkg(subpath = '') {
  const useReact18 = process.env.RAVZ_TEST_REACT_VERSION === '18';
  const baseDir = useReact18
    ? path.join(ROOT, '.cache/react18-test-deps/node_modules')
    : fs.existsSync(path.join(ROOT, '.cache/web-test-deps/node_modules/react'))
      ? path.join(ROOT, '.cache/web-test-deps/node_modules')
      : path.join(ROOT, 'apps/example-react-native/node_modules');
  return path.join(baseDir, subpath);
}

const DIRECT_PACKAGE_MAP = {
  '@ravz/wasm': 'packages/wasm/src/index.ts',
  '@ravz/core': 'packages/core/src/index.ts',
  '@ravz/web': 'packages/web/src/index.ts',
  '@ravz/web/testing': 'packages/web/src/testing/index.ts',
  '@ravz/react': 'packages/react/src/index.ts',
  '@ravz/react/testing': 'packages/react/src/testing/index.ts',
  '@ravz/tokens': 'packages/tokens/src/index.ts',
  '@ravz/icons': 'packages/icons/src/index.ts',
  '@ravz/react-kit': 'packages/react-kit/src/index.ts',
  '@ravz/testing': 'packages/testing/src/index.ts',
};

function resolveForModuleSystem(targetPath, context, nextResolve) {
  const isCjsRequire = Array.isArray(context.conditions) && context.conditions.includes('require');
  return nextResolve(isCjsRequire ? targetPath : pathToFileURL(targetPath).href, context);
}

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (Object.prototype.hasOwnProperty.call(DIRECT_PACKAGE_MAP, specifier)) {
      return nextResolve(
        pathToFileURL(path.join(ROOT, DIRECT_PACKAGE_MAP[specifier])).href,
        context,
      );
    }
    if (specifier === 'react') {
      return resolveForModuleSystem(resolveReactPkg('react/index.js'), context, nextResolve);
    }
    if (specifier === 'react/jsx-runtime') {
      return resolveForModuleSystem(resolveReactPkg('react/jsx-runtime.js'), context, nextResolve);
    }
    if (specifier === 'react-dom') {
      return resolveForModuleSystem(resolveReactPkg('react-dom/index.js'), context, nextResolve);
    }
    if (specifier === 'react-dom/client') {
      return resolveForModuleSystem(resolveReactPkg('react-dom/client.js'), context, nextResolve);
    }
    if (specifier === 'react-dom/server') {
      const browserOrNode = fs.existsSync(resolveReactPkg('react-dom/server.node.js'))
        ? 'react-dom/server.node.js'
        : 'react-dom/server.js';
      return resolveForModuleSystem(resolveReactPkg(browserOrNode), context, nextResolve);
    }
    if (specifier === 'fast-check') {
      return nextResolve(
        pathToFileURL(
          path.join(ROOT, '.cache/web-test-deps/node_modules/fast-check/lib/esm/fast-check.js'),
        ).href,
        context,
      );
    }
    if (
      (specifier.startsWith('./') || specifier.startsWith('../')) &&
      !/\.(mjs|cjs|js|ts|tsx|json|node)$/.test(specifier) &&
      context.parentURL?.startsWith('file://')
    ) {
      const parentDir = path.dirname(fileURLToPath(context.parentURL));
      const tsCandidate = path.resolve(parentDir, `${specifier}.ts`);
      if (fs.existsSync(tsCandidate)) {
        return nextResolve(`${specifier}.ts`, context);
      }
      const tsxCandidate = path.resolve(parentDir, `${specifier}.tsx`);
      if (fs.existsSync(tsxCandidate)) {
        return nextResolve(`${specifier}.tsx`, context);
      }
      const indexTsCandidate = path.resolve(parentDir, specifier, 'index.ts');
      if (fs.existsSync(indexTsCandidate)) {
        return nextResolve(`${specifier}/index.ts`, context);
      }
      const indexTsxCandidate = path.resolve(parentDir, specifier, 'index.tsx');
      if (fs.existsSync(indexTsxCandidate)) {
        return nextResolve(`${specifier}/index.tsx`, context);
      }
    }
    return nextResolve(specifier, context);
  },
});
