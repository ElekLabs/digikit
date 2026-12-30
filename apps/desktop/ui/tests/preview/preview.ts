// Drives the desktop UI preview (the fake host, ui/preview) in headless Chromium for the interaction tests: one Vite server and one
// Chromium per test file, one tab per test. The waits poll the page for a condition (a DOM state or a recorded host call), never a fixed time.
import type { Server } from 'node:http';
import { createServer as listenOn } from 'node:net';
import { fileURLToPath } from 'node:url';
import { createServer, type ViteDevServer } from 'vite';
import { supervisor } from '../../../../../packages/control-client/src/supervisor.ts';
import { connect, evaluate, launchChrome, sleep, type Tab } from '../../../../../tools/devtools/cdp.mjs';
import { byRole, PICK, type Target } from './locator';

export { byRole, byTestId, Locator, type Target } from './locator';

const previewConfig = fileURLToPath(new URL('../../preview/vite.config.ts', import.meta.url));
// the title bar's Workspace menu button: its title carries the workspace's name once the first one is open
const WORKSPACE_MENU = byRole('button', 'Workspace');
const MAC = 4;
const CTRL = 2;
const SHIFT = 8;

async function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const probe = listenOn();
    probe.once('error', reject);
    probe.listen(0, '127.0.0.1', () => {
      const { port } = probe.address() as { port: number };
      probe.close(() => resolve(port));
    });
  });
}

export interface HostCall {
  cmd: string;
  args: unknown;
}

export class PreviewPage {
  /** The shortcut modifier of this platform as the CDP bit: Command on macOS, Control elsewhere. */
  mod = CTRL;
  private query = '';
  private readonly tab: Tab;
  private readonly base: string;

  constructor(tab: Tab, base: string) {
    this.tab = tab;
    this.base = base;
  }

  /** The DevTools session of the tab, for what the page cannot see of itself (a screenshot of a clip). */
  get cdp() {
    return this.tab.cdp;
  }

  /** A PNG of the page, as bytes. */
  async screenshot(): Promise<Buffer> {
    const shot = await this.tab.cdp.send<{ data: string }>('Page.captureScreenshot', { format: 'png' });
    return Buffer.from(shot.data, 'base64');
  }

  eval<T = unknown>(js: string): Promise<T> {
    return evaluate(this.tab.cdp, js);
  }

  /** The element a target names, as an expression (the first match, or null). A string is a CSS selector, kept for what has no better name. */
  private element(target: Target): string {
    return typeof target === 'string' ? `document.querySelector(${JSON.stringify(target)})` : String(target);
  }

  /**
   * Wait for the target, then require exactly one match: a locator that matches nothing or several names the wrong element or an
   * ambiguous one, and taking the first would hide it. A CSS string (kept for what has no better name) keeps its first match.
   */
  private async single(target: Target) {
    await this.until(this.element(target), `${this.describe(target)} to exist`);
    if (typeof target === 'string') return;
    const count = await this.eval<number>(`${target.all}.length`);
    if (count !== 1)
      throw new Error(
        `${this.describe(target)} matches ${count} elements, not one: narrow it (within, a more exact name)`,
      );
  }

  private describe(target: Target): string {
    return typeof target === 'string' ? target : target.label;
  }

  /** Open the preview at `query`, with the page's storage as it is (a reload keeps it). */
  async open(query: string) {
    this.query = query;
    await this.tab.cdp.send('Page.navigate', { url: `${this.base}?${query}` });
    await this.until(`document.readyState === 'complete' && !!${WORKSPACE_MENU}`);
    this.mod = (await this.eval<boolean>('/Mac/i.test(navigator.platform + navigator.userAgent)')) ? MAC : CTRL;
  }

  /** Open the preview with empty storage: the defaults of a first start. */
  async openClean(query: string) {
    await this.tab.cdp.send('Page.navigate', { url: this.base });
    await this.until("document.readyState === 'complete'");
    await this.eval('localStorage.clear()');
    await this.open(query);
  }

  /** Wait until the app's start has opened its first workspace (the Workspace trigger carries its name): commands before that wait for it. */
  workspaceOpen() {
    return this.until(`${WORKSPACE_MENU}?.title.trim() !== 'Workspace'`, 'the first workspace to open');
  }

  /** Open the same address again: the page starts over with the storage it kept. */
  reload() {
    return this.open(this.query);
  }

  /** Poll until `condition` (JavaScript run in the page) is true. */
  async until(condition: string, what = condition) {
    for (let attempt = 0; attempt < 200; attempt++) {
      if (await this.eval<boolean>(`!!(${condition})`)) return;
      await sleep(50);
    }
    throw new Error(`timed out waiting for: ${what}`);
  }

  /** The centre of the element (exactly one match). */
  async rect(target: Target): Promise<{ x: number; y: number }> {
    const what = this.describe(target);
    await this.single(target);
    const box = await this.eval<{ x: number; y: number } | null>(`(() => {
      const el = ${this.element(target)};
      el.scrollIntoView({ block: 'nearest' });
      const r = el.getBoundingClientRect();
      return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()`);
    if (!box) throw new Error(`no ${what}`);
    return box;
  }

  private mouse(type: string, x: number, y: number, buttons: number) {
    return this.tab.cdp.send('Input.dispatchMouseEvent', {
      type,
      x,
      y,
      button: type === 'mouseMoved' ? 'none' : 'left',
      buttons,
      clickCount: type === 'mouseMoved' ? 0 : 1,
    });
  }

  /**
   * A click on the element itself, with no coordinates: the events a click gives a handler (pointerdown, mousedown, focus where the
   * element can take it, pointerup, mouseup, click), dispatched on the element as PointerEvent and MouseEvent (bubbling, composed,
   * button 0). Where the element is on screen, whether it moves or something covers it, does not matter; use `pointerClick` for a
   * test about that. Fails when the element is missing, disabled or hidden.
   */
  async click(target: Target) {
    const name = JSON.stringify(this.describe(target));
    await this.single(target);
    const problem = await this.eval<string>(`(() => {
      const el = ${this.element(target)};
      if (!el) return 'no ' + ${name};
      if (el.matches(':disabled') || el.getAttribute('aria-disabled') === 'true') return ${name} + ' is disabled';
      if (!el.getClientRects().length || getComputedStyle(el).visibility === 'hidden') return ${name} + ' is hidden';
      const init = { bubbles: true, cancelable: true, composed: true, button: 0, view: window };
      const pointer = { pointerId: 1, pointerType: 'mouse', isPrimary: true };
      el.dispatchEvent(new PointerEvent('pointerdown', { ...init, ...pointer, buttons: 1 }));
      el.dispatchEvent(new MouseEvent('mousedown', { ...init, buttons: 1 }));
      if (el instanceof HTMLElement) el.focus({ preventScroll: true });
      el.dispatchEvent(new PointerEvent('pointerup', { ...init, ...pointer }));
      el.dispatchEvent(new MouseEvent('mouseup', init));
      el.dispatchEvent(new MouseEvent('click', init));
      return '';
    })()`);
    if (problem) throw new Error(problem);
  }

  /**
   * A real pointer click through the browser's input path, on the centre of the element: for a test about the clickable area
   * itself (what the pointer hits there). It first waits until the element's rect is the same on two animation frames in a row,
   * so a control that is still moving is pressed where it ends up.
   */
  async pointerClick(target: Target) {
    await this.single(target);
    await this.eval(`new Promise((resolve) => {
      const el = ${this.element(target)};
      const key = () => { const r = el.getBoundingClientRect(); return [r.left, r.top, r.width, r.height].join(); };
      let last = key();
      const frame = () => requestAnimationFrame(() => {
        const now = key();
        if (now === last) resolve(true);
        else { last = now; frame(); }
      });
      frame();
    })`);
    const { x, y } = await this.rect(target);
    await this.mouse('mouseMoved', x, y, 0);
    await this.mouse('mousePressed', x, y, 1);
    await this.mouse('mouseReleased', x, y, 0);
  }

  /** A key press. `shortcut` adds the platform's shortcut modifier (Command or Control), `shift` Shift. */
  async key(key: string, options: { shortcut?: boolean; shift?: boolean } = {}) {
    const letter = /^[a-z]$/i.test(key);
    const code = letter ? `Key${key.toUpperCase()}` : key;
    const modifiers = (options.shortcut ? this.mod : 0) | (options.shift ? SHIFT : 0);
    const base = {
      key,
      code,
      modifiers,
      windowsVirtualKeyCode: letter ? key.toUpperCase().charCodeAt(0) : keyCode(key),
    };
    await this.tab.cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...base });
    await this.tab.cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', ...base });
  }

  /** Press and keep the platform's shortcut modifier alone (Command or Control), as a person holding it. */
  async holdModifier() {
    await this.modifierEvent('rawKeyDown', this.mod);
  }

  /** Let go of the modifier. */
  async releaseModifier() {
    await this.modifierEvent('keyUp', 0);
  }

  private modifierEvent(type: string, modifiers: number) {
    const mac = this.mod === MAC;
    return this.tab.cdp.send('Input.dispatchKeyEvent', {
      type,
      key: mac ? 'Meta' : 'Control',
      code: mac ? 'MetaLeft' : 'ControlLeft',
      modifiers,
      windowsVirtualKeyCode: mac ? 91 : 17,
    });
  }

  /** The calls the page made of the fake host, in order (ui/preview/workspace-mock.ts). */
  calls(cmd?: string): Promise<HostCall[]> {
    return this.eval<HostCall[]>(
      `window.__hostCalls.filter((c) => ${cmd ? `c.cmd === ${JSON.stringify(cmd)}` : 'true'})`,
    );
  }

  /** The window asks to close (the native event of the fake host). */
  closeRequest() {
    return this.eval("window.__emit('workbench-quit-requested')");
  }

  /** Drop the debugging socket; the tab itself goes with Chromium. */
  dropSocket() {
    this.tab.cdp.ws.close();
  }
}

function keyCode(key: string): number {
  const codes: Record<string, number> = {
    Enter: 13,
    Escape: 27,
    ArrowLeft: 37,
    ArrowUp: 38,
    ArrowRight: 39,
    ArrowDown: 40,
    End: 35,
    Home: 36,
    Tab: 9,
  };
  return codes[key] ?? 0;
}

export interface Preview {
  newPage(size?: [number, number]): Promise<PreviewPage>;
  stop(): Promise<void>;
}

/** Start the preview's Vite server and a headless Chromium. */
export async function startPreview(): Promise<Preview> {
  const server: ViteDevServer = await createServer({
    configFile: previewConfig,
    logLevel: 'error',
    server: { host: '127.0.0.1', port: await freePort(), strictPort: false },
  });
  // The tests never edit a source: end the file watcher before it has watched anything. Closing a live fsevents watcher over the workspace
  // was the slow step of the stop (1 to 17 s, Vite's close waits for it), and `server.watch: null` is dropped by the merge with the config file.
  await server.watcher.close();
  await server.listen();
  const base = server.resolvedUrls?.local[0];
  if (!base) throw new Error('the preview server has no address');
  const port = await freePort();
  const chrome = launchChrome(port);
  const pages: PreviewPage[] = [];
  return {
    async newPage(size = [1440, 900]) {
      const tab = await connect(port);
      await tab.cdp.send('Page.enable');
      // every document of the tab gets the resolver the locators call (locator.ts)
      await tab.cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__pick = ${PICK}` });
      await tab.cdp.send('Emulation.setDeviceMetricsOverride', {
        width: size[0],
        height: size[1],
        deviceScaleFactor: 1,
        mobile: false,
      });
      const page = new PreviewPage(tab, base);
      pages.push(page);
      return page;
    },
    async stop() {
      // Chromium goes first and for good: its exit closes every tab and the page sockets (the HMR websocket included), so neither
      // the per-tab HTTP close (which never answers when Chromium is starved) nor the server close waits on a live connection.
      for (const p of pages) p.dropSocket();
      await chrome.stop();
      // Vite's close waits for its dependency optimizer and for open sockets: end the sockets first, and name the step when it hangs.
      await supervisor.step('exit', 'closing the preview Vite server', async () => {
        (server.httpServer as Server | null)?.closeAllConnections();
        await server.close();
      });
    },
  };
}
