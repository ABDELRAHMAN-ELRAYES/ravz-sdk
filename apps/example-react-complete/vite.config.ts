import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';

const APP_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(APP_DIR, '../..');
const WASM_PATH = path.join(REPO_ROOT, 'packages/wasm/wasm/ravz_wasm.wasm');

/**
 * Serves the compiled Rust/WASM binary at `/ravz_wasm.wasm` during `vite dev`
 * and emits it into the production bundle during `vite build`.
 */
function serveRavzWasm(): Plugin {
  return {
    name: 'ravz-serve-wasm',
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (req.url === '/ravz_wasm.wasm' || req.url?.startsWith('/ravz_wasm.wasm?')) {
          if (!fs.existsSync(WASM_PATH)) {
            res.statusCode = 500;
            res.setHeader('Content-Type', 'text/plain; charset=utf-8');
            res.end(
              'Missing ravz_wasm.wasm. Run `./tools/build/build-wasm.sh` from the repository root first.',
            );
            return;
          }
          res.statusCode = 200;
          res.setHeader('Content-Type', 'application/wasm');
          res.setHeader('Cache-Control', 'no-cache');
          fs.createReadStream(WASM_PATH).pipe(res);
          return;
        }
        next();
      });
    },
    generateBundle() {
      if (fs.existsSync(WASM_PATH)) {
        this.emitFile({
          type: 'asset',
          fileName: 'ravz_wasm.wasm',
          source: fs.readFileSync(WASM_PATH),
        });
      }
    },
  };
}

export default defineConfig({
  plugins: [serveRavzWasm()],
  resolve: {
    dedupe: ['react', 'react-dom'],
    alias: [
      {
        find: /^react$/,
        replacement: path.join(APP_DIR, 'node_modules/react'),
      },
      {
        find: /^react-dom$/,
        replacement: path.join(APP_DIR, 'node_modules/react-dom'),
      },
      {
        find: /^react-dom\/client$/,
        replacement: path.join(APP_DIR, 'node_modules/react-dom/client.js'),
      },
      {
        find: '@ravz/react-kit/styles.css',
        replacement: path.join(REPO_ROOT, 'packages/react-kit/dist/styles.css'),
      },
      {
        find: '@ravz/react-kit',
        replacement: path.join(REPO_ROOT, 'packages/react-kit/dist/index.js'),
      },
      {
        find: '@ravz/react',
        replacement: path.join(REPO_ROOT, 'packages/react/dist/index.js'),
      },
      {
        find: '@ravz/tokens',
        replacement: path.join(REPO_ROOT, 'packages/tokens/dist/index.js'),
      },
      {
        find: '@ravz/icons',
        replacement: path.join(REPO_ROOT, 'packages/icons/dist/index.js'),
      },
      {
        find: '@ravz/core',
        replacement: path.join(REPO_ROOT, 'packages/core/dist/index.js'),
      },
      {
        find: '@ravz/web',
        replacement: path.join(REPO_ROOT, 'packages/web/dist/index.js'),
      },
      {
        find: '@ravz/wasm',
        replacement: path.join(REPO_ROOT, 'packages/wasm/dist/index.js'),
      },
    ],
  },
  server: {
    port: 5173,
    fs: {
      allow: [REPO_ROOT],
    },
  },
  optimizeDeps: {
    include: ['react', 'react-dom', 'react-dom/client'],
  },
});
