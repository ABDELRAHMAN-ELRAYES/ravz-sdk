import fs from 'node:fs';
import { registerHooks } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (specifier === '@ravz/wasm') {
      return nextResolve(pathToFileURL(path.join(ROOT, 'packages/wasm/src/index.ts')).href, context);
    }
    if (specifier === '@ravz/core') {
      return nextResolve(pathToFileURL(path.join(ROOT, 'packages/core/src/index.ts')).href, context);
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
