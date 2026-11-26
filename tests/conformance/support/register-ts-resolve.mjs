import fs from 'node:fs';
import { registerHooks } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

registerHooks({
  resolve(specifier, context, nextResolve) {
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
