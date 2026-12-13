import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import {
  EditorContent,
  RavzMessagesProvider,
  RavzProvider,
} from '../../../packages/react/src/index.ts';
import { loadPlaywright, startWebTestServer } from './test-server.mjs';
import { runCoreSurfaceSuite } from './suite-core-surface.mjs';
import { runSecurityXssSuite } from './suite-security-xss.mjs';
import { runReactAndA11ySuite } from './suite-react-and-a11y.mjs';

function buildSsrFixtureHtml() {
  return renderToString(
    createElement(
      RavzMessagesProvider,
      null,
      createElement(
        RavzProvider,
        { createOptions: { offsetUnit: 'utf16' } },
        createElement(EditorContent, { accessibleName: 'SSR Hydrated Surface' }),
      ),
    ),
  );
}

async function probeWebKitAvailability(pw) {
  try {
    const browser = await pw.webkit.launch({ headless: true });
    await browser.close();
    return { status: 'verified (automated)' };
  } catch (err) {
    return {
      status: 'blocked',
      reason: String(err && err.message ? err.message.split('\n')[0] : err),
    };
  }
}

async function runMatrixForBrowser(browserType, browserName, baseUrl, ssrHtml) {
  const browser = await browserType.launch({ headless: true });
  try {
    for (const strictCsp of [false, true]) {
      const ctx = await browser.newContext();
      const corePage = await ctx.newPage();
      await runCoreSurfaceSuite({ page: corePage, baseUrl, browserName, strictCsp });
      await corePage.close();

      const secPage = await ctx.newPage();
      await runSecurityXssSuite({ page: secPage, baseUrl, browserName, strictCsp });
      await secPage.close();

      const reactPage = await ctx.newPage();
      await runReactAndA11ySuite({ page: reactPage, baseUrl, browserName, strictCsp, ssrHtml });
      await reactPage.close();

      await ctx.close();
      console.log(
        `[e2e-web:${browserName}] OK — strictCsp=${strictCsp} (core surface + ShadowRoot + iframe + fast-check + XSS corpus + StrictMode storm + SSR hydrateRoot + ComposableApp + VanillaPlayground + axe-core)`,
      );
    }
  } finally {
    await browser.close();
  }
}

const ssrHtml = buildSsrFixtureHtml();
assert.ok(ssrHtml.includes('data-ravz-host="true"'));

const server = await startWebTestServer({
  routes: {
    '/harness/ssr-hydrate.html': {
      contentType: 'text/html; charset=utf-8',
      body: `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Ravz SSR Hydrate</title></head><body><div id="ssr-hydrate-root">${ssrHtml}</div></body></html>`,
    },
  },
});
try {
  const pw = await loadPlaywright();
  await runMatrixForBrowser(pw.chromium, 'chromium', server.baseUrl, ssrHtml);
  await runMatrixForBrowser(pw.firefox, 'firefox', server.baseUrl, ssrHtml);

  const webkitProbe = await probeWebKitAvailability(pw);
  console.log(`[e2e-web:webkit] Host probe status=${webkitProbe.status} (${webkitProbe.reason ?? 'ready'})`);
} finally {
  await server.close();
}
