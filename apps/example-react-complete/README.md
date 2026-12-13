# Ravz SDK — Interactive React Web App (`@ravz/example-react-complete`)

A runnable React + Vite web application for trying the Ravz SDK (`<RavzEditor>`, the compiled Rust/WASM block document engine, themes, RTL Arabic, slash menu, floating toolbar, block handles, and live canonical JSON inspection) as an end user.

## Prerequisites

From the repository root, make sure the WASM binary and TypeScript packages are built:

```bash
./tools/build/build-wasm.sh
./tools/build/build-web-packages.sh
```

## Run locally

```bash
cd apps/example-react-complete
pnpm install
pnpm dev
```

Then open [http://localhost:5173](http://localhost:5173) in your browser.

## Production build & preview

```bash
cd apps/example-react-complete
pnpm build
pnpm preview
```
