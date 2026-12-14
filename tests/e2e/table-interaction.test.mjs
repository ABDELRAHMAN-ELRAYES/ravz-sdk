import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require(path.resolve('.cache/web-test-deps/node_modules/playwright'));

const distDir = path.resolve('apps/example-react-complete/dist');
const MIME = {
  '.html': 'text/html',
  '.js': 'application/javascript',
  '.css': 'text/css',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
};

const server = http.createServer((req, res) => {
  const urlPath = (req.url || '/').split('?')[0];
  let filePath = path.join(distDir, urlPath === '/' ? 'index.html' : urlPath);
  if (!fs.existsSync(filePath)) filePath = path.join(distDir, 'index.html');
  res.writeHead(200, { 'Content-Type': MIME[path.extname(filePath)] || 'application/octet-stream' });
  fs.createReadStream(filePath).pipe(res);
});

async function run() {
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const { port } = server.address();
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });

  await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: 'networkidle' });
  await page.waitForSelector('[data-ravz-surface]');

  // Insert default 3x3 table via + picker
  const firstBlock = page.locator('[data-ravz-block-id]').first();
  await firstBlock.hover();
  await page.locator('[data-ravz-part="block-handle"] button').nth(0).click();
  await page.waitForSelector('[data-ravz-part="slash-menu"]');
  await page.locator('[data-ravz-part="slash-menu"] button', { hasText: 'Table' }).click();
  await page.waitForSelector('[data-ravz-table-overlay="true"]');
  await page.waitForTimeout(120);

  // 1. Default 3x3 table: zero overflow, full-width col bar, full-height row bar, full-height boundary
  const geom = await page.evaluate(() => {
    const sw = document.querySelector('[data-ravz-table-scroll="true"]');
    const table = document.querySelector('[data-ravz-table-inner="true"]');
    const col0Cell = document.querySelector('tr[data-ravz-table-row-index="0"] [data-ravz-table-col-index="0"]');
    const row0 = document.querySelector('tr[data-ravz-table-row-index="0"]');
    const colBar0 = document.querySelector('[data-ravz-table-col-bar="0"]');
    const rowBar0 = document.querySelector('[data-ravz-table-row-bar="0"]');
    const boundary0 = document.querySelector('[data-ravz-table-boundary="0"]');
    return {
      overflow: sw.scrollWidth > sw.clientWidth,
      col0WidthDiff: Math.abs(colBar0.getBoundingClientRect().width - col0Cell.getBoundingClientRect().width),
      row0HeightDiff: Math.abs(rowBar0.getBoundingClientRect().height - row0.getBoundingClientRect().height),
      boundaryHeightDiff: Math.abs(boundary0.getBoundingClientRect().height - table.getBoundingClientRect().height),
    };
  });
  assert.equal(geom.overflow, false, 'default 3x3 table must not overflow');
  assert.ok(geom.col0WidthDiff <= 2, `col bar matches col width (diff=${geom.col0WidthDiff})`);
  assert.ok(geom.row0HeightDiff <= 2, `row bar matches row height (diff=${geom.row0HeightDiff})`);
  assert.ok(geom.boundaryHeightDiff <= 2, `boundary spans full table height (diff=${geom.boundaryHeightDiff})`);

  // 2. Boundary resize: Escape cancels, release commits +100px
  const b0Rect = await page.locator('[data-ravz-table-boundary="0"]').boundingBox();
  const initialCol0W = (await page.locator('tr[data-ravz-table-row-index="0"] [data-ravz-table-col-index="0"]').boundingBox()).width;
  await page.mouse.move(b0Rect.x + b0Rect.width / 2, b0Rect.y + b0Rect.height / 2);
  await page.mouse.down();
  await page.mouse.move(b0Rect.x + b0Rect.width / 2 + 100, b0Rect.y + b0Rect.height / 2, { steps: 6 });
  await page.waitForTimeout(40);
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await page.waitForTimeout(80);
  const afterEscW = (await page.locator('tr[data-ravz-table-row-index="0"] [data-ravz-table-col-index="0"]').boundingBox()).width;
  assert.ok(Math.abs(afterEscW - initialCol0W) <= 2, 'Escape cancels resize');

  const b0Rect2 = await page.locator('[data-ravz-table-boundary="0"]').boundingBox();
  await page.mouse.move(b0Rect2.x + b0Rect2.width / 2, b0Rect2.y + b0Rect2.height / 2);
  await page.mouse.down();
  await page.mouse.move(b0Rect2.x + b0Rect2.width / 2 + 100, b0Rect2.y + b0Rect2.height / 2, { steps: 8 });
  await page.waitForTimeout(40);
  await page.mouse.up();
  await page.waitForTimeout(120);
  const afterResizeW = (await page.locator('tr[data-ravz-table-row-index="0"] [data-ravz-table-col-index="0"]').boundingBox()).width;
  assert.ok(afterResizeW >= initialCol0W + 85, `resize grew col 0 (${initialCol0W} -> ${afterResizeW})`);

  // 2b. Middle column (col 1) shrink by -80px: ONLY col 1 shrinks from right edge; col 0 & col 2 widths + col 1 left edge stay fixed
  const beforeMid = await page.evaluate(() => {
    const cells = Array.from(document.querySelectorAll('tr[data-ravz-table-row-index="0"] [data-ravz-table-col-index]'));
    return cells.map((c) => ({ w: Math.round(c.getBoundingClientRect().width), l: Math.round(c.getBoundingClientRect().left) }));
  });
  const b1 = await page.locator('[data-ravz-table-boundary="1"]').boundingBox();
  await page.mouse.move(b1.x + b1.width / 2, b1.y + b1.height / 2);
  await page.mouse.down();
  await page.mouse.move(b1.x + b1.width / 2 - 80, b1.y + b1.height / 2, { steps: 6 });
  await page.waitForTimeout(50);
  await page.mouse.up();
  await page.waitForTimeout(120);
  const afterMid = await page.evaluate(() => {
    const cells = Array.from(document.querySelectorAll('tr[data-ravz-table-row-index="0"] [data-ravz-table-col-index]'));
    return cells.map((c) => ({ w: Math.round(c.getBoundingClientRect().width), l: Math.round(c.getBoundingClientRect().left) }));
  });
  assert.ok(Math.abs(afterMid[0].w - beforeMid[0].w) <= 1, `col 0 width preserved (${beforeMid[0].w} -> ${afterMid[0].w})`);
  assert.ok(Math.abs(afterMid[1].l - beforeMid[1].l) <= 1, `col 1 left edge fixed (${beforeMid[1].l} -> ${afterMid[1].l})`);
  assert.ok(Math.abs(afterMid[1].w - (beforeMid[1].w - 80)) <= 2, `col 1 shrunk by 80px (${beforeMid[1].w} -> ${afterMid[1].w})`);
  assert.ok(Math.abs(afterMid[2].w - beforeMid[2].w) <= 1, `col 2 width preserved (${beforeMid[2].w} -> ${afterMid[2].w})`);

  // 3. Pull add-row down 2 steps -> live ghosts appear -> release commits 5 rows
  const addRowBox = await page.locator('[data-ravz-block-control="table-add-row"]').boundingBox();
  const rowH = (await page.locator('tr[data-ravz-table-row-index="0"]').boundingBox()).height;
  await page.mouse.move(addRowBox.x + addRowBox.width / 2, addRowBox.y + addRowBox.height / 2);
  await page.mouse.down();
  await page.mouse.move(addRowBox.x + addRowBox.width / 2, addRowBox.y + addRowBox.height / 2 + rowH * 2 + 4, { steps: 8 });
  await page.waitForTimeout(50);
  const ghostRowCount = await page.locator('tr[data-ravz-table-ghost="true"]').count();
  assert.equal(ghostRowCount, 2, '2 ghost rows visible during pull-down');
  await page.mouse.up();
  await page.waitForTimeout(120);
  assert.equal(await page.locator('tr[data-ravz-table-row-index]').count(), 5, '5 rows after pull-down commit');

  // 4. Push add-row up 2 steps on empty rows -> pending-remove marks appear -> release shrinks back to 3
  const addRowBox2 = await page.locator('[data-ravz-block-control="table-add-row"]').boundingBox();
  await page.mouse.move(addRowBox2.x + addRowBox2.width / 2, addRowBox2.y + addRowBox2.height / 2);
  await page.mouse.down();
  await page.mouse.move(addRowBox2.x + addRowBox2.width / 2, addRowBox2.y + addRowBox2.height / 2 - rowH * 2 - 4, { steps: 8 });
  await page.waitForTimeout(50);
  const pendingCount = await page.locator('tr[data-ravz-table-pending-remove="true"]').count();
  assert.equal(pendingCount, 2, '2 trailing rows marked pending-remove during push-up');
  await page.mouse.up();
  await page.waitForTimeout(120);
  assert.equal(await page.locator('tr[data-ravz-table-row-index]').count(), 3, '3 rows after push-up commit');

  // 5. Content protection: put text in row 2 (last row) -> push-up stops & badge says "Row has content"
  const lastRowInput = page.locator('[data-ravz-table-cell="true"][data-ravz-table-row="2"][data-ravz-table-col="0"]');
  await lastRowInput.click();
  await lastRowInput.fill('Keep me');
  await lastRowInput.blur();
  await page.waitForTimeout(100);
  const addRowBox3 = await page.locator('[data-ravz-block-control="table-add-row"]').boundingBox();
  await page.mouse.move(addRowBox3.x + addRowBox3.width / 2, addRowBox3.y + addRowBox3.height / 2);
  await page.mouse.down();
  await page.mouse.move(addRowBox3.x + addRowBox3.width / 2, addRowBox3.y + addRowBox3.height / 2 - rowH * 2, { steps: 6 });
  await page.waitForTimeout(50);
  const badgeText = await page.locator('[data-ravz-table-drag-badge="true"]').textContent();
  assert.ok(badgeText.startsWith('Row has content'), `content protection badge shown (${badgeText})`);
  await page.mouse.up();
  await page.waitForTimeout(100);
  assert.equal(await page.locator('tr[data-ravz-table-row-index]').count(), 3, 'row with text preserved');

  // 6. Click column bar -> full column highlighted + menu opens with live grid -> Escape clears
  const colBar0 = page.locator('[data-ravz-table-col-bar="0"]');
  await colBar0.click({ force: true });
  await page.waitForSelector('[data-ravz-part="table-axis-menu"]');
  const selectedCells = await page.locator('[data-ravz-axis-selected="true"]').count();
  assert.equal(selectedCells, 3, 'all 3 cells in column 0 highlighted');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(60);
  assert.equal(await page.locator('[data-ravz-axis-selected="true"]').count(), 0, 'selection cleared on menu close');

  // 7. Drag column bar 0 -> 2 reorders cleanly without freezing
  const c0Input = page.locator('[data-ravz-table-cell="true"][data-ravz-table-row="0"][data-ravz-table-col="0"]');
  await c0Input.click();
  await c0Input.fill('COL_A');
  await c0Input.blur();
  await page.waitForTimeout(80);
  const col0BarBox = await page.locator('[data-ravz-table-col-bar="0"]').boundingBox();
  const col2BarBox = await page.locator('[data-ravz-table-col-bar="2"]').boundingBox();
  await page.mouse.move(col0BarBox.x + col0BarBox.width / 2, col0BarBox.y + col0BarBox.height / 2);
  await page.mouse.down();
  await page.mouse.move(col2BarBox.x + col2BarBox.width - 4, col2BarBox.y + col2BarBox.height / 2, { steps: 6 });
  await page.waitForTimeout(40);
  await page.mouse.up();
  await page.waitForTimeout(120);
  const movedText = await page.locator('[data-ravz-table-cell="true"][data-ravz-table-row="0"][data-ravz-table-col="2"]').inputValue();
  assert.equal(movedText, 'COL_A', 'column 0 dragged to column 2 cleanly');
  const stuckGesture = await page.evaluate(() => ({
    gesture: document.querySelector('[data-ravz-table-inner="true"]')?.getAttribute('data-ravz-table-gesture'),
    cursor: document.body.style.cursor,
  }));
  assert.equal(stuckGesture.gesture, null, 'gesture cleared after reorder');
  assert.equal(stuckGesture.cursor, '', 'body cursor restored after reorder');

  // 7b. Real keyboard typing (key-by-key) WITHOUT blurring, then shrink column -> all chars kept, wraps, row grows, zero freeze
  const wrapCell = page.locator('[data-ravz-table-cell="true"][data-ravz-table-row="0"][data-ravz-table-col="0"]');
  await wrapCell.click();
  await page.keyboard.type('This is a long sentence inside a table cell that must wrap cleanly when resized narrower');
  const rowHeightBeforeWrap = (await page.locator('tr[data-ravz-table-row-index="0"]').boundingBox()).height;
  const b0Wrap = await page.locator('[data-ravz-table-boundary="0"]').boundingBox();
  await page.mouse.move(b0Wrap.x + b0Wrap.width / 2, b0Wrap.y + b0Wrap.height / 2);
  await page.mouse.down();
  await page.mouse.move(b0Wrap.x + b0Wrap.width / 2 - 110, b0Wrap.y + b0Wrap.height / 2, { steps: 6 });
  await page.waitForTimeout(50);
  await page.mouse.up();
  await page.waitForTimeout(120);
  const wrapResult = await page.evaluate(() => {
    const ta = document.querySelector('[data-ravz-table-cell="true"][data-ravz-table-row="0"][data-ravz-table-col="0"]');
    const row = document.querySelector('tr[data-ravz-table-row-index="0"]');
    return {
      value: ta?.value,
      rowHeight: row?.getBoundingClientRect().height,
      gesture: document.querySelector('[data-ravz-table-inner="true"]')?.getAttribute('data-ravz-table-gesture'),
      cursor: document.body.style.cursor,
    };
  });
  assert.equal(
    wrapResult.value,
    'This is a long sentence inside a table cell that must wrap cleanly when resized narrower',
    'unsaved text preserved on resize without blur',
  );
  assert.ok(wrapResult.rowHeight > rowHeightBeforeWrap, `row grew on wrap (${rowHeightBeforeWrap} -> ${wrapResult.rowHeight})`);
  assert.equal(wrapResult.gesture, null, 'no stuck gesture after typing+resize');
  assert.equal(wrapResult.cursor, '', 'no stuck cursor after typing+resize');

  // 8. Annotation shortcuts inside table cells (Ctrl+B, Ctrl+I)
  const cell00 = page.locator('[data-ravz-table-cell="true"][data-ravz-table-row="0"][data-ravz-table-col="0"]');
  await cell00.click();
  await page.keyboard.press('Control+b');
  await page.keyboard.press('Control+i');
  await page.waitForTimeout(40);
  const cellFmt = await page.evaluate(() => {
    const td = document.querySelector('tr[data-ravz-table-row-index="0"] [data-ravz-table-col-index="0"]');
    const inp = td?.querySelector('[data-ravz-table-cell="true"]');
    const cs = inp ? getComputedStyle(inp) : null;
    return {
      bold: td?.getAttribute('data-ravz-cell-bold'),
      italic: td?.getAttribute('data-ravz-cell-italic'),
      computedWeight: cs?.fontWeight,
      computedStyle: cs?.fontStyle,
    };
  });
  assert.equal(cellFmt.bold, 'true', 'Ctrl+B bolds table cell');
  assert.equal(cellFmt.italic, 'true', 'Ctrl+I italicizes table cell');
  assert.equal(Number(cellFmt.computedWeight) >= 600, true, `bold visibly applied (weight=${cellFmt.computedWeight})`);
  assert.equal(cellFmt.computedStyle, 'italic', `italic visibly applied (style=${cellFmt.computedStyle})`);

  // 9. Add-row rail sits below scroller (never covers scrollbar), tab shapes, and full-page scrollbar not on centered content
  const layoutCheck = await page.evaluate(() => {
    const scrollEl = document.querySelector('[data-ravz-table-scroll="true"]');
    const addRow = document.querySelector('[data-ravz-block-control="table-add-row"]');
    const colBar = document.querySelector('[data-ravz-table-col-bar="0"]');
    const rowBar = document.querySelector('[data-ravz-table-row-bar="0"]');
    const content = document.querySelector('[data-ravz-part="content"]');
    const colCs = getComputedStyle(colBar);
    const rowCs = getComputedStyle(rowBar);
    return {
      addRowBelowScroller: addRow.getBoundingClientRect().top >= scrollEl.getBoundingClientRect().bottom - 1,
      colBottomRadiusZero: colCs.borderBottomLeftRadius === '0px' && colCs.borderBottomRightRadius === '0px',
      rowRightRadiusZero: rowCs.borderTopRightRadius === '0px' && rowCs.borderBottomRightRadius === '0px',
      contentOverflowY: getComputedStyle(content).overflowY,
    };
  });
  assert.equal(layoutCheck.addRowBelowScroller, true, 'add-row button below scroller');
  assert.equal(layoutCheck.colBottomRadiusZero, true, 'col tab flat on bottom');
  assert.equal(layoutCheck.rowRightRadiusZero, true, 'row tab flat on right');
  assert.equal(layoutCheck.contentOverflowY, 'visible', 'centered content does not own vertical scrollbar');

  // 10. Divider block handle vertically centered on <hr>
  await firstBlock.hover();
  await page.locator('[data-ravz-part="block-handle"] button').nth(0).click();
  await page.waitForSelector('[data-ravz-part="slash-menu"]');
  await page.locator('[data-ravz-part="slash-menu"] button', { hasText: 'Divider' }).click();
  await page.waitForSelector('[data-ravz-block-kind="core.divider"]');
  await page.locator('[data-ravz-block-kind="core.divider"]').hover();
  await page.waitForTimeout(100);
  const dividerAlign = await page.evaluate(() => {
    const hr = document.querySelector('[data-ravz-block-kind="core.divider"]').getBoundingClientRect();
    const handle = document.querySelector('[data-ravz-part="block-handle"]').getBoundingClientRect();
    return Math.abs((hr.top + hr.height / 2) - (handle.top + handle.height / 2));
  });
  assert.ok(dividerAlign <= 3, `divider handle vertically centered (diff=${dividerAlign}px)`);

  assert.deepEqual(errors, [], `unexpected browser errors: ${errors.join('; ')}`);
  console.log('[table-interaction.test] ALL CHECKS PASSED', { geom, initialCol0W, afterResizeW, ghostRowCount, pendingCount, badgeText, selectedCells, layoutCheck, dividerAlign });

  await browser.close();
  server.close();
}

run().catch((err) => {
  console.error(err);
  server.close();
  process.exit(1);
});
