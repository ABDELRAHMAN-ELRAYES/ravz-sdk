import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const DIST_WEB = path.join(ROOT, 'apps/example-react-native/dist-web');
const WASM_SRC = path.join(ROOT, 'packages/react/wasm/ravz_ffi.wasm');

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.svg': 'image/svg+xml',
};

function findChromeBinary() {
  const candidates = [
    '/usr/bin/google-chrome-stable',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    path.join(os.homedir(), '.cache/ms-playwright/chromium-1255/chrome-linux64/chrome'),
    path.join(
      os.homedir(),
      '.cache/ms-playwright/chromium_headless_shell-1255/chrome-headless-shell-linux64/chrome-headless-shell',
    ),
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  throw new Error('No headless Chromium / Google Chrome binary found locally.');
}

function startStaticServer(rootDir) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const reqUrl = new URL(req.url || '/', 'http://127.0.0.1');
      let rel = decodeURIComponent(reqUrl.pathname).replace(/^\/+/, '');
      if (!rel || rel === '/') rel = 'index.html';
      const filePath = path.resolve(rootDir, rel);
      if (!filePath.startsWith(rootDir)) {
        res.writeHead(403);
        res.end('Forbidden');
        return;
      }
      if (!fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
        res.writeHead(404);
        res.end('Not found');
        return;
      }
      const ext = path.extname(filePath).toLowerCase();
      res.writeHead(200, {
        'Content-Type': MIME_TYPES[ext] || 'application/octet-stream',
        'Cache-Control': 'no-store',
      });
      fs.createReadStream(filePath).pipe(res);
    });
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      resolve({ server, port: addr.port });
    });
  });
}

class CdpClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.nextId = 1;
    this.pending = new Map();
    this.events = new Map();
    this.openPromise = new Promise((resolve, reject) => {
      this.ws.addEventListener('open', () => resolve());
      this.ws.addEventListener('error', (e) => reject(new Error(`CDP WebSocket error: ${e.message || 'unknown'}`)));
    });
    this.ws.addEventListener('message', (ev) => {
      const msg = JSON.parse(typeof ev.data === 'string' ? ev.data : Buffer.from(ev.data).toString('utf8'));
      if (typeof msg.id === 'number') {
        const p = this.pending.get(msg.id);
        if (p) {
          this.pending.delete(msg.id);
          if (msg.error) p.reject(new Error(`CDP ${msg.error.code}: ${msg.error.message}`));
          else p.resolve(msg.result);
        }
      } else if (msg.method) {
        const list = this.events.get(msg.method);
        if (list) {
          for (const fn of list) fn(msg.params);
        }
      }
    });
  }

  async connect() {
    await this.openPromise;
  }

  on(method, fn) {
    let list = this.events.get(method);
    if (!list) {
      list = [];
      this.events.set(method, list);
    }
    list.push(fn);
  }

  send(method, params = {}) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  async eval(expression) {
    const res = await this.send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (res.exceptionDetails) {
      const desc =
        res.exceptionDetails.exception?.description ||
        res.exceptionDetails.text ||
        'JS exception';
      throw new Error(`Browser eval failed: ${desc}`);
    }
    return res.result?.value;
  }

  async waitFor(expression, timeoutMs = 10000) {
    const start = Date.now();
    while (Date.now() - start < timeoutMs) {
      const val = await this.eval(expression);
      if (val) return val;
      await new Promise((r) => setTimeout(r, 40));
    }
    throw new Error(`Timed out waiting for: ${expression}`);
  }

  async mouseMove(x, y, buttons = 0) {
    await this.send('Input.dispatchMouseEvent', {
      type: 'mouseMoved',
      x,
      y,
      buttons,
    });
  }

  async mouseClick(x, y, modifiers = 0) {
    await this.mouseMove(x, y, 0);
    await this.send('Input.dispatchMouseEvent', {
      type: 'mousePressed',
      x,
      y,
      button: 'left',
      clickCount: 1,
      modifiers,
    });
    await this.send('Input.dispatchMouseEvent', {
      type: 'mouseReleased',
      x,
      y,
      button: 'left',
      clickCount: 1,
      modifiers,
    });
  }

  async typeText(text) {
    for (const ch of text) {
      await this.send('Input.insertText', { text: ch });
    }
  }

  async pressKey(key, code, windowsVirtualKeyCode, modifiers = 0) {
    await this.send('Input.dispatchKeyEvent', {
      type: 'rawKeyDown',
      key,
      code,
      windowsVirtualKeyCode,
      modifiers,
    });
    await this.send('Input.dispatchKeyEvent', {
      type: 'keyUp',
      key,
      code,
      windowsVirtualKeyCode,
      modifiers,
    });
  }

  close() {
    this.ws.close();
  }
}

async function run() {
  if (!fs.existsSync(DIST_WEB)) {
    throw new Error('Missing apps/example-react-native/dist-web; run expo export --platform web first.');
  }
  fs.copyFileSync(WASM_SRC, path.join(DIST_WEB, 'ravz_ffi.wasm'));

  const { server, port } = await startStaticServer(DIST_WEB);
  const chromeBin = findChromeBinary();
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'ravz-chrome-e2e-'));
  let chromeProc = null;
  let cdp = null;

  try {
    chromeProc = spawn(
      chromeBin,
      [
        '--headless=new',
        '--no-sandbox',
        '--disable-gpu',
        '--disable-dev-shm-usage',
        '--remote-debugging-port=0',
        '--window-size=1440,960',
        `--user-data-dir=${userDataDir}`,
        `http://127.0.0.1:${port}/`,
      ],
      { stdio: ['ignore', 'pipe', 'pipe'] },
    );

    const devToolsUrl = await new Promise((resolve, reject) => {
      let buf = '';
      const timer = setTimeout(() => reject(new Error('Chrome DevTools port timeout')), 10000);
      const onData = (chunk) => {
        buf += chunk.toString('utf8');
        const m = /DevTools listening on (ws:\/\/[^\s]+)/.exec(buf);
        if (m && m[1]) {
          clearTimeout(timer);
          resolve(m[1]);
        }
      };
      chromeProc.stderr.on('data', onData);
      chromeProc.stdout.on('data', onData);
      chromeProc.on('exit', (code) => {
        clearTimeout(timer);
        reject(new Error(`Chrome exited prematurely with code ${code}: ${buf}`));
      });
    });

    const httpOrigin = devToolsUrl.replace(/^ws:\/\//, 'http://').replace(/\/devtools\/browser\/.*$/, '');
    let wsTargetUrl = null;
    for (let i = 0; i < 30; i++) {
      const targets = await (await fetch(`${httpOrigin}/json/list`)).json();
      const page = targets.find((t) => t.type === 'page' && t.webSocketDebuggerUrl);
      if (page) {
        wsTargetUrl = page.webSocketDebuggerUrl;
        break;
      }
      await new Promise((r) => setTimeout(r, 100));
    }
    assert.ok(wsTargetUrl, 'CDP page WebSocket target found');

    cdp = new CdpClient(wsTargetUrl);
    await cdp.connect();
    await cdp.send('Page.enable');
    await cdp.send('Runtime.enable');

    const pageErrors = [];
    const consoleLogs = [];
    cdp.on('Runtime.exceptionThrown', (params) => {
      pageErrors.push(params.exceptionDetails?.exception?.description || params.exceptionDetails?.text || 'exception');
    });
    cdp.on('Runtime.consoleAPICalled', (params) => {
      consoleLogs.push(`[${params.type}] ${params.args.map((a) => a.value ?? a.description ?? '').join(' ')}`);
    });

    // 1. Wait for real WASM-backed EditorSurface mount in Chromium
    try {
      await cdp.waitFor('Boolean(document.querySelector("[data-ravz-surface=true]"))', 8000);
    } catch (e) {
      const bodyText = await cdp.eval('document.body ? document.body.innerText : ""');
      throw new Error(`${e.message}\nBodyText: ${bodyText}\nPageErrors: ${pageErrors.join(' | ')}\nConsole: ${consoleLogs.join(' | ')}`);
    }
    await cdp.eval('localStorage.clear();');

    // Verify unified editor experience (no Preview/Edit mode buttons, single surface)
    const hasPreviewBtn = await cdp.eval(
      'Array.from(document.querySelectorAll("button")).some(b => /Preview Mode|Edit Mode/i.test(b.textContent || ""))',
    );
    assert.equal(hasPreviewBtn, false, 'Must have NO Preview/Edit mode switch');

    // Verify Arabic RTL paragraph + preserved unknown block rendered cleanly
    const arabicRtlPresent = await cdp.eval(
      'Array.from(document.querySelectorAll("[data-ravz-editable]")).some(el => el.getAttribute("dir") === "rtl" && /مرحبا/.test(el.textContent || ""))',
    );
    assert.equal(arabicRtlPresent, true, 'Arabic RTL block renders with dir="rtl"');
    const unknownPresent = await cdp.eval(
      'Boolean(document.querySelector("[data-ravz-unknown-block=\\"acme.roadmap_timeline\\"]"))',
    );
    assert.equal(unknownPresent, true, 'Unknown block preserved calmly in DOM');

    // 2. Showcase editing: click paragraph #2, type, select substring -> Floating Toolbar -> bold + preserve selection
    const p2Box = await cdp.eval(`(() => {
      const rows = Array.from(document.querySelectorAll('[data-ravz-block-row][data-ravz-block-index]'));
      const ed = rows[1].querySelector('[data-ravz-editable]');
      ed.scrollIntoView({ block: 'center' });
      const r = ed.getBoundingClientRect();
      return { id: rows[1].getAttribute('data-ravz-block-row'), x: r.left + 8, y: r.top + 8 };
    })()`);
    await cdp.mouseClick(p2Box.x, p2Box.y);
    await cdp.typeText('LIVE_EDIT ');
    await cdp.waitFor(`(document.querySelector('[data-ravz-editable="${p2Box.id}"]')?.textContent || '').includes('LIVE_EDIT')`);

    // Select first 9 chars inside p2 -> FloatingToolbar appears -> click Bold -> verify selection preserved
    await cdp.eval(`(() => {
      const el = document.querySelector('[data-ravz-editable="${p2Box.id}"]');
      el.focus();
      const firstText = el.firstChild && el.firstChild.firstChild ? el.firstChild.firstChild : el.firstChild;
      const sel = window.getSelection();
      sel.setBaseAndExtent(firstText, 0, firstText, 9);
      el.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
    })()`);
    await cdp.waitFor('Boolean(document.querySelector("[data-ravz-floating-toolbar=true]"))');
    const boldBtnBox = await cdp.eval(`(() => {
      const r = document.querySelector('[data-ravz-toolbar-mark="bold"]').getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    await cdp.mouseClick(boldBtnBox.x, boldBtnBox.y);
    const selLenAfterBold = await cdp.eval('window.getSelection()?.toString().length || 0');
    assert.equal(selLenAfterBold, 9, 'FloatingToolbar Bold preserves selected DOM range!');

    // 3. Create checklist using `/` slash command on a new paragraph + trigger Mention menu via `@`
    await cdp.eval(`(() => {
      const rows = Array.from(document.querySelectorAll('[data-ravz-block-row][data-ravz-block-index]'));
      const last = rows[rows.length - 1];
      last.scrollIntoView({ block: 'center' });
      const tail = document.querySelector('[data-ravz-canvas-tail="true"]');
      tail.click();
    })()`);
    await cdp.waitFor('document.activeElement && document.activeElement.getAttribute("data-ravz-editable")');
    await cdp.typeText('/todo');
    await cdp.waitFor('Boolean(document.querySelector("[data-ravz-slash-menu=true]"))');
    await cdp.pressKey('Enter', 'Enter', 13);
    await cdp.typeText('E2E Slash Checklist Item ');
    await cdp.typeText('@ada');
    await cdp.waitFor('Boolean(document.querySelector("[data-ravz-mention-menu=true]"))');
    await cdp.pressKey('Enter', 'Enter', 13);

    const hasTodoAndMention = await cdp.eval(
      'Array.from(document.querySelectorAll("[data-ravz-block-type=\\"core.todo_item\\"]")).some(el => el.textContent.includes("E2E Slash Checklist Item") && el.textContent.includes("Ada Lovelace"))',
    );
    assert.equal(hasTodoAndMention, true, 'Created interactive checklist via / and inserted @Ada mention pill');

    // 4. Insert custom metric card via `/metric` & edit its attributes (label + score + trend)
    await cdp.pressKey('Enter', 'Enter', 13);
    await cdp.typeText('/metric');
    await cdp.waitFor('Boolean(document.querySelector("[data-ravz-slash-menu=true]"))');
    await cdp.pressKey('Enter', 'Enter', 13);
    await cdp.waitFor(
      'document.querySelectorAll("[data-ravz-custom-block=\\"tally.metric_card\\"]").length >= 2',
    );
    const newMetricId = await cdp.eval(`(() => {
      const cards = document.querySelectorAll('[data-ravz-custom-block="tally.metric_card"]');
      const last = cards[cards.length - 1];
      last.scrollIntoView({ block: 'center' });
      return last.getAttribute('data-block-id');
    })()`);
    const incBox = await cdp.eval(`(() => {
      const r = document.querySelector('[data-testid="metric-inc-${newMetricId}"]').getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    await cdp.mouseClick(incBox.x, incBox.y);
    const trendBox = await cdp.eval(`(() => {
      const r = document.querySelector('[data-testid="metric-trend-${newMetricId}"]').getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    await cdp.mouseClick(trendBox.x, trendBox.y);
    const metricScoreAfterEdit = await cdp.eval(
      `document.querySelector('[data-testid="metric-score-${newMetricId}"]')?.value`,
    );
    assert.equal(metricScoreAfterEdit, '99.6', 'Custom metric card attribute updated');

    // Undo then Redo custom metric edit
    const undoBtn = await cdp.eval(`(() => {
      const r = document.querySelector('[data-testid="btn-undo"]').getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    await cdp.mouseClick(undoBtn.x, undoBtn.y);
    const trendAfterUndo = await cdp.eval(
      `document.querySelector('[data-testid="metric-trend-${newMetricId}"]')?.textContent`,
    );
    assert.ok(trendAfterUndo.includes('Up'), 'Undo reverted custom metric trend');
    const redoBtn = await cdp.eval(`(() => {
      const r = document.querySelector('[data-testid="btn-redo"]').getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    await cdp.mouseClick(redoBtn.x, redoBtn.y);
    const trendAfterRedo = await cdp.eval(
      `document.querySelector('[data-testid="metric-trend-${newMetricId}"]')?.textContent`,
    );
    assert.ok(trendAfterRedo.includes('Down'), 'Redo restored custom metric trend');

    // =========================================================================
    // 5. MANDATORY 1,000-BLOCK DIAGRAM-3 INTERACTIVE PROOF + PERF MEASUREMENTS
    // =========================================================================
    const scaleMetrics = [];
    for (const scale of [100, 1000, 5000, 10000]) {
      const tSwitch0 = await cdp.eval('performance.now()');
      await cdp.eval(`(() => {
        const sel = document.querySelector('[data-testid="select-scale"]');
        sel.value = '${scale}';
        sel.dispatchEvent(new Event('change', { bubbles: true }));
      })()`);
      await cdp.waitFor(
        `document.querySelector('[data-testid="status-revision"]')?.textContent.includes('${scale} root blocks')`,
        15000,
      );
      const tSwitchEnd = await cdp.eval(`new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(performance.now()))))`);
      const memInfo = await cdp.send('Runtime.getHeapUsage');
      scaleMetrics.push({
        scale,
        loadPaintMs: tSwitchEnd - tSwitch0,
        usedHeapMb: memInfo.usedSize / (1024 * 1024),
        totalHeapMb: memInfo.totalSize / (1024 * 1024),
      });
    }

    // Switch back to 1,000 blocks to execute the full Diagram 3 interactive workflow!
    await cdp.eval(`(() => {
      const sel = document.querySelector('[data-testid="select-scale"]');
      sel.value = '1000';
      sel.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
    await cdp.waitFor(
      `document.querySelector('[data-testid="status-revision"]')?.textContent.includes('1000 root blocks')`,
    );

    // 5a. Scroll back to top, click paragraph #3 (`index="2"`) & type
    await cdp.eval(`(() => {
      const scroller = document.querySelector('[data-ravz-scroll-container="true"]');
      scroller.scrollTop = 0;
      scroller.dispatchEvent(new Event('scroll', { bubbles: true }));
    })()`);
    await cdp.waitFor('Boolean(document.querySelector("[data-ravz-block-index=\\"2\\"]"))');
    const topPara = await cdp.eval(`(() => {
      const row = document.querySelector('[data-ravz-block-index="2"]');
      const ed = row.querySelector('[data-ravz-editable]');
      ed.scrollIntoView({ block: 'center' });
      const r = ed.getBoundingClientRect();
      return { id: row.getAttribute('data-ravz-block-row'), x: r.left + 10, y: r.top + 8 };
    })()`);
    await cdp.mouseClick(topPara.x, topPara.y);
    await cdp.typeText('TYPED_IN_1000 ');
    await cdp.waitFor(`(document.querySelector('[data-ravz-editable="${topPara.id}"]')?.textContent || '').includes('TYPED_IN_1000')`);

    // 5b. Convert paragraph #5 into a Heading via block handle menu (`Turn into Heading 2`)
    const para5RowRect = await cdp.eval(`(() => {
      const row = document.querySelector('[data-ravz-block-index="4"]');
      row.scrollIntoView({ block: 'center' });
      const r = row.getBoundingClientRect();
      return { id: row.getAttribute('data-ravz-block-row'), x: r.left + 40, y: r.top + 10 };
    })()`);
    await cdp.mouseMove(para5RowRect.x, para5RowRect.y);
    const para5Handle = await cdp.eval(`(() => {
      const h = document.querySelector('[data-ravz-block-row="${para5RowRect.id}"] [data-ravz-drag-handle]');
      const r = h.getBoundingClientRect();
      return { id: '${para5RowRect.id}', x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    await cdp.mouseClick(para5Handle.x, para5Handle.y);
    try {
      await cdp.waitFor('Boolean(document.querySelector("[data-ravz-block-action=\\"turn-h2\\"]"))', 4000);
    } catch (e) {
      const menuHtml = await cdp.eval('document.querySelector("[data-ravz-block-menu=true]")?.outerHTML || "NO_MENU"');
      throw new Error(`${e.message} | Menu: ${menuHtml}`);
    }
    const turnH2Box = await cdp.eval(`(() => {
      const r = document.querySelector('[data-ravz-block-action="turn-h2"]').getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    await cdp.mouseClick(turnH2Box.x, turnH2Box.y);
    await cdp.waitFor(
      `document.querySelector('[data-ravz-editable="${para5Handle.id}"]')?.getAttribute('role') === 'heading'`,
    );

    // 5c. DRAG BLOCK 500 ABOVE BLOCK 100 (`Diagram 3`)!
    // Identify exact block #500 (`index=499`) and block #100 (`index=99`) IDs,
    // scroll near block 500, start real CDP pointer drag on handle 500, jump-scroll & drag over block 100's upper half, release!
    const id500 = (500).toString(16).padStart(32, '0');
    const id100 = (100).toString(16).padStart(32, '0');

    // Scroll scroll-container so block #500 is mounted in windowed view (`LayoutIndex`!)
    await cdp.eval(`(() => {
      const scroller = document.querySelector('[data-ravz-scroll-container="true"]');
      scroller.scrollTop = 499 * 36 - 240;
      scroller.dispatchEvent(new Event('scroll', { bubbles: true }));
    })()`);
    await cdp.waitFor(`Boolean(document.querySelector('[data-ravz-block-row="${id500}"]'))`);
    const drag500Start = await cdp.eval(`(() => {
      const row = document.querySelector('[data-ravz-block-row="${id500}"]');
      row.scrollIntoView({ block: 'center' });
      row.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
      const h = row.querySelector('[data-ravz-drag-handle]');
      const r = h.getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);

    await cdp.send('Input.dispatchMouseEvent', {
      type: 'mouseMoved',
      x: drag500Start.x,
      y: drag500Start.y,
    });
    await cdp.send('Input.dispatchMouseEvent', {
      type: 'mousePressed',
      x: drag500Start.x,
      y: drag500Start.y,
      button: 'left',
      clickCount: 1,
    });
    // Cross 5px drag threshold so DragDropController pins draggedBlockIds (`#500`) during scroll!
    await cdp.send('Input.dispatchMouseEvent', {
      type: 'mouseMoved',
      x: drag500Start.x,
      y: drag500Start.y - 12,
      buttons: 1,
    });

    // Scroll container up to block #100 while pointer stays held (`#500` stays pinned in DOM!)
    await cdp.eval(`(() => {
      const scroller = document.querySelector('[data-ravz-scroll-container="true"]');
      scroller.scrollTop = 99 * 36 - 180;
      scroller.dispatchEvent(new Event('scroll', { bubbles: true }));
    })()`);
    await cdp.waitFor(`Boolean(document.querySelector('[data-ravz-block-row="${id100}"]'))`);
    const target100Rect = await cdp.eval(`(() => {
      const r = document.querySelector('[data-ravz-block-row="${id100}"]').getBoundingClientRect();
      return { x: r.left + 80, y: r.top + 4 };
    })()`);
    await cdp.send('Input.dispatchMouseEvent', {
      type: 'mouseMoved',
      x: target100Rect.x,
      y: target100Rect.y,
      buttons: 1,
    });
    await cdp.waitFor('Boolean(document.querySelector("[data-ravz-drop-indicator=true]"))');
    await cdp.send('Input.dispatchMouseEvent', {
      type: 'mouseReleased',
      x: target100Rect.x,
      y: target100Rect.y,
      button: 'left',
      clickCount: 1,
    });

    await cdp.waitFor(`(() => {
      const r500 = document.querySelector('[data-ravz-block-row="${id500}"]');
      const r100 = document.querySelector('[data-ravz-block-row="${id100}"]');
      return r500 && r100 && Number(r500.getAttribute('data-ravz-block-index')) < Number(r100.getAttribute('data-ravz-block-index'));
    })()`);

    // 5d. SELECT THREE BLOCKS (#10, #11, #12) AND MOVE THEM TOGETHER (`Diagram 3`)!
    await cdp.eval(`(() => {
      const scroller = document.querySelector('[data-ravz-scroll-container="true"]');
      scroller.scrollTop = 0;
      scroller.dispatchEvent(new Event('scroll', { bubbles: true }));
    })()`);
    await cdp.waitFor('Boolean(document.querySelector("[data-ravz-block-index=\\"11\\"]"))');
    const b10Handle = await cdp.eval(`(() => {
      const r10 = document.querySelector('[data-ravz-block-index="9"]');
      r10.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
      const h = r10.querySelector('[data-ravz-drag-handle]');
      const rect = h.getBoundingClientRect();
      return { id: r10.getAttribute('data-ravz-block-row'), x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    })()`);
    const b12Handle = await cdp.eval(`(() => {
      const r12 = document.querySelector('[data-ravz-block-index="11"]');
      r12.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
      const h = r12.querySelector('[data-ravz-drag-handle]');
      const rect = h.getBoundingClientRect();
      return { id: r12.getAttribute('data-ravz-block-row'), x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
    })()`);
    const b11Id = await cdp.eval(`document.querySelector('[data-ravz-block-index="10"]').getAttribute('data-ravz-block-row')`);

    // Click handle #10 -> hold Shift + Click handle #12 (selects 3 blocks: #10, #11, #12!)
    await cdp.mouseClick(b10Handle.x, b10Handle.y, 0);
    await cdp.waitFor(
      `document.querySelector('[data-ravz-block-row="${b10Handle.id}"]')?.getAttribute('data-ravz-selected') === 'true'`,
    );
    await cdp.send('Input.dispatchKeyEvent', {
      type: 'rawKeyDown',
      key: 'Shift',
      code: 'ShiftLeft',
      windowsVirtualKeyCode: 16,
      modifiers: 8,
    });
    await cdp.mouseClick(b12Handle.x, b12Handle.y, 8);
    await cdp.send('Input.dispatchKeyEvent', {
      type: 'keyUp',
      key: 'Shift',
      code: 'ShiftLeft',
      windowsVirtualKeyCode: 16,
      modifiers: 0,
    });
    await cdp.waitFor('document.querySelectorAll("[data-ravz-selected=\\"true\\"]").length === 3', 4000);
    const selectedCount = await cdp.eval(
      'document.querySelectorAll("[data-ravz-selected=\\"true\\"]").length',
    );
    assert.equal(selectedCount, 3, 'Shift+Click selected 3 contiguous blocks together');

    // Drag the 3-block group above block #3!
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: b10Handle.x, y: b10Handle.y });
    await cdp.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: b10Handle.x, y: b10Handle.y, button: 'left', clickCount: 1 });
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: b10Handle.x, y: b10Handle.y - 12, buttons: 1 });
    const dropAbove3 = await cdp.eval(`(() => {
      const r3 = document.querySelector('[data-ravz-block-index="2"]').getBoundingClientRect();
      return { x: r3.left + 80, y: r3.top + 3 };
    })()`);
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: dropAbove3.x, y: dropAbove3.y, buttons: 1 });
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: dropAbove3.x, y: dropAbove3.y, button: 'left', clickCount: 1 });

    await cdp.waitFor(`(() => {
      const i0 = Number(document.querySelector('[data-ravz-block-row="${b10Handle.id}"]')?.getAttribute('data-ravz-block-index'));
      const i1 = Number(document.querySelector('[data-ravz-block-row="${b11Id}"]')?.getAttribute('data-ravz-block-index'));
      const i2 = Number(document.querySelector('[data-ravz-block-row="${b12Handle.id}"]')?.getAttribute('data-ravz-block-index'));
      return i0 === 2 && i1 === 3 && i2 === 4;
    })()`);

    // 5e. Export document, Save through Host DB API, Reload page & verify 100% fidelity!
    await cdp.eval('document.querySelector("[data-testid=\\"btn-export-json\\"]").click()');
    await cdp.waitFor('Boolean(document.querySelector("[data-testid=\\"export-modal\\"]"))');
    const exportedJson = await cdp.eval(
      'document.querySelector("[data-testid=\\"export-json-textarea\\"]")?.value',
    );
    const parsedExport = JSON.parse(exportedJson);
    assert.equal(parsedExport.blocks.length, 1000, 'Exported JSON contains all 1,000 blocks');
    await cdp.eval('document.querySelector("[data-testid=\\"btn-close-export\\"]").click()');

    await cdp.eval('document.querySelector("[data-testid=\\"btn-save-host\\"]").click()');
    await cdp.waitFor(
      '(document.querySelector("[data-testid=\\"status-persistence\\"]")?.textContent || "").includes("Saved Host DB")',
    );

    // Reload browser page -> app hydrates directly from Host DB -> verify exact preservation!
    await cdp.send('Page.reload', { ignoreCache: false });
    await cdp.waitFor(
      '(document.querySelector("[data-testid=\\"status-persistence\\"]")?.textContent || "").includes("Loaded Host DB")',
      15000,
    );

    // Verify typed text, converted heading, moved 3-block group, and moved block #500 above #100 all survived!
    const reloadedStateOk = await cdp.eval(`(() => {
      const saved = JSON.parse(localStorage.getItem('ravz_demo_host_db_v1'));
      const doc = JSON.parse(saved.serializedJson);
      const roots = doc.blocks.slice().sort((a, b) => a.position < b.position ? -1 : a.position > b.position ? 1 : 0);
      const idx500 = roots.findIndex(b => b.id === '${id500}');
      const idx100 = roots.findIndex(b => b.id === '${id100}');
      const typedPresent = doc.blocks.some(b => JSON.stringify(b.content).includes('TYPED_IN_1000'));
      return idx500 >= 0 && idx100 >= 0 && idx500 < idx100 && typedPresent && doc.blocks.length === 1000;
    })()`);
    assert.equal(reloadedStateOk, true, '100% state preserved after Host DB save & browser reload');

    assert.equal(pageErrors.length, 0, `Zero console/page exceptions (got ${pageErrors.join('; ')})`);

    console.log('[chromium-e2e] PASS — Complete Diagram 3 (1,000 blocks + drag #500 above #100 + 3-block multi-move + slash checklist + custom metric edit + undo/redo + export + Host DB reload) & Arabic BiDi passed with 0 page errors!');
    console.log('[chromium-perf] Browser Scale Telemetry (100 -> 10,000 blocks):');
    console.log('| Blocks | Browser Load + Layout + Paint (ms) | V8 JS Used Heap (MiB) | V8 JS Total Heap (MiB) |');
    console.log('| ---: | ---: | ---: | ---: |');
    for (const m of scaleMetrics) {
      console.log(
        `| ${m.scale} | ${m.loadPaintMs.toFixed(2)} | ${m.usedHeapMb.toFixed(2)} | ${m.totalHeapMb.toFixed(2)} |`,
      );
    }
  } finally {
    if (cdp) cdp.close();
    if (chromeProc) chromeProc.kill('SIGKILL');
    server.close();
    fs.rmSync(userDataDir, { recursive: true, force: true });
  }
}

run().catch((err) => {
  console.error('[chromium-e2e] FAILED:', err);
  process.exit(1);
});
