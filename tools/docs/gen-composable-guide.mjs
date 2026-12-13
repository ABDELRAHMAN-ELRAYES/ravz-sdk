import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const EXAMPLE_SRC = path.join(ROOT, 'apps/example-react-composable/src/index.ts');
const GUIDE_PATH = path.join(ROOT, 'docs/guides/composable-editor.md');

function extractSnippet(source, tag) {
  const start = `// ---GUIDE-SNIPPET:${tag}-start---\n`;
  const end = `\n// ---GUIDE-SNIPPET:${tag}-end---`;
  const i = source.indexOf(start);
  const j = source.indexOf(end);
  if (i === -1 || j === -1) {
    throw new Error(`Missing GUIDE-SNIPPET marker '${tag}' in apps/example-react-composable/src/index.ts`);
  }
  return source.slice(i + start.length, j);
}

export function buildComposableGuideMarkdown() {
  const src = fs.readFileSync(EXAMPLE_SRC, 'utf8');
  return [
    '# Building a Custom Composable Editor with `@ravz/react` and `@ravz/web`',
    '',
    '> Every code snippet in this guide is mechanically extracted from and drift-checked against [apps/example-react-composable/src/index.ts](../../apps/example-react-composable/src/index.ts).',
    '',
    '---',
    '',
    '## 1. Core Integration Principles',
    '',
    '1. **Engine Authority (`ADR-W01`, `ADR-W04`):** Do not pass a React `value` prop on every keystroke. Pass initial JSON once via `createOptions.documentJson`, observe commits via `useEditorEvent` / `editor.exportDocument()`, and use `editor.replaceDocument()` only when switching entire documents.',
    '2. **Empty Host Container (`ADR-W06`):** `<EditorContent />` renders one empty `<div data-ravz-host="true">` on both server and client; `@ravz/web` owns all editable block DOM nodes inside.',
    '3. **Zero Shipped CSS (`ADR-W11`):** Target `[data-ravz-*]` (`DOM_CONTRACT_ATTRIBUTES`) and `[data-state]` / `[data-disabled]` / `[data-active]` in your own CSS Modules, Tailwind classes, or design system.',
    '',
    '---',
    '',
    '## 2. Provider Setup & Ownership (`RavzProvider`)',
    '',
    '```ts',
    extractSnippet(src, 'provider-setup'),
    '```',
    '',
    '---',
    '',
    '## 3. Declarative Extensions, Host Handlers & Isolated React Islands',
    '',
    '```ts',
    extractSnippet(src, 'extensions-and-islands'),
    '```',
    '',
    '---',
    '',
    '## 4. Accessible Headless Toolbar, Dropdown Menu, Dialog & Extension Items',
    '',
    '```ts',
    extractSnippet(src, 'custom-toolbar'),
    '```',
    '',
    '---',
    '',
    '## 5. Framework-Free Vanilla DOM Usage (`@ravz/web` Only)',
    '',
    'Applications without React mount `createSurface(container, { editor, accessibleName })` directly from `@ravz/web` — see [apps/playground-web/src/vanilla.ts](../../apps/playground-web/src/vanilla.ts).',
    '',
  ].join('\n');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const expected = buildComposableGuideMarkdown();
  if (process.argv.includes('--check')) {
    const actual = fs.existsSync(GUIDE_PATH) ? fs.readFileSync(GUIDE_PATH, 'utf8') : '';
    if (actual !== expected) {
      console.error('[composable-guide] ERROR: docs/guides/composable-editor.md drifted from apps/example-react-composable/src/index.ts!');
      process.exit(1);
    }
    console.log('[composable-guide] OK — docs/guides/composable-editor.md matches compiled proof app snippets.');
  } else {
    fs.writeFileSync(GUIDE_PATH, expected);
    console.log('[composable-guide] Wrote docs/guides/composable-editor.md');
  }
}
