// Level integration: the desktop UI preview (the fake host) in Chromium. What it proves is what only a real page shows: keyboard focus and
// the top layer in the menus, one shortcut press doing one thing, the enlarged screen, the dock's two sides and their survival of a reload,
// and the close question. The pure rules behind them are host tests (menu-keys, shortcuts, dock-layout, workspace-decisions).
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import { closePrompt } from '../../src/workspace/workspace-decisions';
import { byRole, startPreview, type Preview, type PreviewPage } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

async function page(query = 'page=emulator', size?: [number, number]): Promise<PreviewPage> {
  const p = await preview.newPage(size);
  await p.openClean(query);
  await p.workspaceOpen();
  return p;
}

const WORKSPACE_BUTTON = '.workspace-trigger';
const WORKSPACE_MENU = '.menu-popover[aria-label="Workspace"]';
const menuOpen = (p: PreviewPage, menu = WORKSPACE_MENU) =>
  p.eval<boolean>(`document.querySelector(${JSON.stringify(menu)})?.matches(':popover-open') ?? false`);
const focusedRow = (p: PreviewPage) =>
  p.eval<string>(`document.activeElement?.classList.contains('menu-row') ? document.activeElement.textContent : ''`);
const buttonFocused = (p: PreviewPage) =>
  p.eval<boolean>(`document.activeElement === document.querySelector(${JSON.stringify(WORKSPACE_BUTTON)})`);
/** The dock is on screen, and how often it appeared or went away since `watchDock`. */
const dockShown = (p: PreviewPage) => p.eval<boolean>("!!document.querySelector('.workbench-dock')");
const watchDock = (p: PreviewPage) =>
  p.eval(`(() => {
    window.__dockChanges = 0;
    let shown = !!document.querySelector('.workbench-dock');
    new MutationObserver(() => {
      const now = !!document.querySelector('.workbench-dock');
      if (now !== shown) window.__dockChanges++;
      shown = now;
    }).observe(document.body, { childList: true, subtree: true });
  })()`);
const dockChanges = (p: PreviewPage) => p.eval<number>('window.__dockChanges');
/** Each side of the dock: its tabs in order, the active one in brackets. */
const sides = (p: PreviewPage) =>
  p.eval<string[]>(
    `[...document.querySelectorAll('.dock-pane')].map((pane) => [...pane.querySelectorAll('.dock-pick')].map((b) => b.getAttribute('aria-pressed') === 'true' ? '[' + b.textContent + ']' : b.textContent).join(' '))`,
  );
const dockButton = (label: string) => `.dock-button[aria-label="${label}"]`;
/** What has the keyboard focus: the side it is on, its text, and whether it is that side's active tab. */
const focusedTab = (p: PreviewPage) =>
  p.eval<string>(
    `[document.activeElement.closest('section')?.getAttribute('aria-label'), document.activeElement.textContent, document.activeElement.getAttribute('aria-pressed')].join(', ')`,
  );

describe('menus', () => {
  test('the Workspace menu opens from its button and Escape returns focus to it', async () => {
    const p = await page();
    expect(await menuOpen(p)).toBe(false);
    await p.click(WORKSPACE_BUTTON);
    await p.until(`document.querySelector('${WORKSPACE_MENU}').matches(':popover-open')`);
    await p.key('Escape');
    await p.until(`!document.querySelector('${WORKSPACE_MENU}').matches(':popover-open')`);
    expect(await buttonFocused(p)).toBe(true);
  });

  test('the arrow keys move between rows and Enter runs the row on the fake host', async () => {
    const p = await page();
    await p.eval(`document.querySelector('${WORKSPACE_BUTTON}').focus()`);
    await p.key('ArrowDown');
    await p.until(`document.activeElement?.classList.contains('menu-row')`);
    const first = await focusedRow(p);
    await p.key('ArrowDown');
    await p.until(`document.activeElement.textContent !== ${JSON.stringify(first)}`);
    const second = await focusedRow(p);
    await p.key('ArrowUp');
    await p.until(`document.activeElement.textContent === ${JSON.stringify(first)}`);
    // the second row is Open…: Enter runs it, the menu closes and the host is asked to pick a folder once
    expect(await p.calls('workspace_pick')).toHaveLength(0);
    await p.key('ArrowDown');
    await p.until(`document.activeElement.textContent === ${JSON.stringify(second)}`);
    await p.key('Enter');
    await p.until(`window.__hostCalls.some((c) => c.cmd === 'workspace_pick')`);
    expect(await p.calls('workspace_pick')).toHaveLength(1);
    expect(await menuOpen(p)).toBe(false);
  });

  test('ArrowRight opens a submenu into its first row and ArrowLeft closes it back to the parent row', async () => {
    const p = await page();
    // a recent workspace gives the Open Recent submenu a row to enter
    await p.eval(
      `localStorage.setItem('digikit.workspaces.recent', JSON.stringify([{ root: '/preview/workspaces/demo', name: 'Demo' }]))`,
    );
    await p.reload();
    await p.workspaceOpen();
    await p.eval(`document.querySelector('${WORKSPACE_BUTTON}').focus()`);
    await p.key('ArrowDown');
    await p.until(`document.activeElement?.classList.contains('menu-row')`);
    // the arrows go down to the Open Recent submenu (Open Recent is the menu's only submenu)
    await p.key('ArrowDown');
    await p.key('ArrowDown');
    await p.until(`document.activeElement.getAttribute('aria-haspopup') === 'menu'`);
    const parent = await focusedRow(p);
    await p.key('ArrowRight');
    await p.until(`document.activeElement.closest('.menu-popover') !== document.querySelector('${WORKSPACE_MENU}')`);
    expect(await menuOpen(p, '.menu-popover[aria-label="Open Recent"]')).toBe(true);
    await p.key('ArrowLeft');
    await p.until(`document.activeElement.textContent === ${JSON.stringify(parent)}`);
    expect(await menuOpen(p, '.menu-popover[aria-label="Open Recent"]')).toBe(false);
    expect(await menuOpen(p)).toBe(true);
  });
});

describe('shortcuts', () => {
  test('the dock shortcut toggles the dock exactly once per press', async () => {
    const p = await page();
    const before = await dockShown(p);
    await watchDock(p);
    await p.key('j', { shortcut: true });
    await p.until(`!!document.querySelector('.workbench-dock') === ${!before}`);
    expect(await dockChanges(p)).toBe(1);
    await p.key('j', { shortcut: true });
    await p.until(`!!document.querySelector('.workbench-dock') === ${before}`);
    expect(await dockChanges(p)).toBe(2);
  });

  test('the sidebar runs once per click of its button, its fold arrow and its shortcut, and is one state', async () => {
    const p = await page();
    const button = 'button[aria-label="Sidebar"]';
    const pressed = () => p.eval<string>(`document.querySelector('${button}').getAttribute('aria-pressed')`);
    const closed = () => p.eval<boolean>(`document.querySelector('.sidebar').classList.contains('closed')`);
    expect(await pressed()).toBe('true');
    await p.click(button);
    await p.until(`document.querySelector('${button}').getAttribute('aria-pressed') === 'false'`);
    expect(await closed()).toBe(true);
    await p.click('.sidebar button[aria-label="Expand sidebar"]');
    await p.until(`document.querySelector('${button}').getAttribute('aria-pressed') === 'true'`);
    expect(await closed()).toBe(false);
    await p.key('0', { shortcut: true });
    await p.until(`document.querySelector('${button}').getAttribute('aria-pressed') === 'false'`);
    // one press, one flip: the next press brings it back rather than leaving it where two flips would
    await p.key('0', { shortcut: true });
    await p.until(`document.querySelector('${button}').getAttribute('aria-pressed') === 'true'`);
    expect(await closed()).toBe(false);
  });

  test('Open… asks the host once from its menu row and once from its shortcut', async () => {
    const p = await page();
    await p.click(WORKSPACE_BUTTON);
    await p.until(`document.querySelector('${WORKSPACE_MENU}').matches(':popover-open')`);
    await p.eval(`[...document.querySelectorAll('.menu-row')].find((r) => r.textContent.startsWith('Open…')).click()`);
    await p.until(`window.__hostCalls.some((c) => c.cmd === 'workspace_pick')`);
    expect(await p.calls('workspace_pick')).toHaveLength(1);
    await p.key('o', { shortcut: true });
    await p.until(`window.__hostCalls.filter((c) => c.cmd === 'workspace_pick').length === 2`);
    expect(await p.calls('workspace_pick')).toHaveLength(2);
  });

  test('a shortcut works while a notice shows: the notice is not a menu', async () => {
    const p = await preview.newPage();
    // boot=failed: the start of the emulator fails and posts an error notice, which stays on the page
    await p.openClean('page=emulator&boot=failed');
    await p.workspaceOpen();
    await p.until(`!!document.querySelector('[data-testid="notices"]')`, 'the notice strip to show');
    const before = await dockShown(p);
    await p.key('j', { shortcut: true });
    await p.until(`!!document.querySelector('.workbench-dock') === ${!before}`);
  });

  test('the in-app shortcut does not fire while a text field has focus or a menu is open', async () => {
    const p = await page();
    const before = await dockShown(p);
    await watchDock(p);
    // a text field of the page
    await p.eval(
      `(() => { const input = document.createElement('input'); input.id = 'probe'; document.body.append(input); input.focus(); })()`,
    );
    await p.key('j', { shortcut: true });
    await p.eval(`document.getElementById('probe').remove()`);
    // an open menu
    await p.click(WORKSPACE_BUTTON);
    await p.until(`document.querySelector('${WORKSPACE_MENU}').matches(':popover-open')`);
    await p.key('j', { shortcut: true });
    await p.key('Escape');
    await p.until(`!document.querySelector('${WORKSPACE_MENU}').matches(':popover-open')`);
    expect(await dockChanges(p)).toBe(0);
    // with neither, the same press works: the two refusals were the guards, not a dead shortcut
    await p.key('j', { shortcut: true });
    await p.until(`!!document.querySelector('.workbench-dock') === ${!before}`);
    expect(await dockChanges(p)).toBe(1);
  });
});

describe('screen focus', () => {
  test('a click on the device screen enlarges it; Escape and a click restore it', async () => {
    const p = await page();
    const focused = () => p.eval<boolean>("!!document.querySelector('.screen-focus')");
    await p.until("document.querySelector('.screen-enlarge')");
    await p.click('.screen-enlarge');
    await p.until("document.querySelector('.screen-focus')");
    expect(await p.eval("document.querySelector('.surface').hidden")).toBe(true);
    await p.key('Escape');
    await p.until("!document.querySelector('.screen-focus')");
    expect(await p.eval("document.querySelector('.surface').hidden")).toBe(false);
    await p.click('.screen-enlarge');
    await p.until("document.querySelector('.screen-focus')");
    await p.click('.screen-focus-button');
    await p.until("!document.querySelector('.screen-focus')");
    expect(await focused()).toBe(false);
  });
});

describe('side panes', () => {
  test('real clicks fold the sidebar to a rail, a rail icon switches page, and the inspector arrow folds too', async () => {
    const p = await page();
    const sidebarRail = () => p.eval<boolean>("document.querySelector('.sidebar').classList.contains('closed')");
    const current = () =>
      p.eval<string | null>(
        "document.querySelector('.sidebar [aria-current=page]')?.getAttribute('aria-label') ?? null",
      );
    // The sidebar's width eases; a click aimed at a moving arrow misses it, so a click waits until the width stops changing.
    const sidebarAt = (width: number) =>
      `document.querySelector('.sidebar').getBoundingClientRect().width === ${width}`;
    const inspector = () =>
      p.eval<string | null>(
        "document.querySelector('.side-fold[aria-label$=\"inspector\"]')?.getAttribute('aria-expanded') ?? null",
      );
    const first = await inspector();
    await p.click('.side-fold[aria-label$="inspector"]');
    await p.until(
      `document.querySelector('.side-fold[aria-label$="inspector"]')?.getAttribute('aria-expanded') !== ${JSON.stringify(first)}`,
    );
    expect(await sidebarRail()).toBe(false);
    await p.click('.sidebar .side-fold');
    await p.until("document.querySelector('.sidebar').classList.contains('closed')");
    await p.until(sidebarAt(46));
    expect(await p.eval("document.querySelector('.tb-btn[aria-label=\"Sidebar\"]').getAttribute('aria-pressed')")).toBe(
      'false',
    );
    const before = await current();
    await p.click('.sidebar .side[aria-label="Transfer"]');
    await p.until(`document.querySelector('.sidebar [aria-current=page]')?.getAttribute('aria-label') === 'Transfer'`);
    expect(before).not.toBe('Transfer');
    await p.until(sidebarAt(46));
    await p.click('.sidebar .side-fold');
    await p.until("!document.querySelector('.sidebar').classList.contains('closed')");
  });
});

describe('dock', () => {
  test('split, move and the resize survive a reload, and the close of the right side ends the split', async () => {
    const p = await page();
    if (!(await dockShown(p))) {
      await p.key('j', { shortcut: true });
      await p.until("document.querySelector('.workbench-dock')");
    }
    await p.until('document.querySelector(\'.dock-button[title^="Split"]\')');
    await p.click('.dock-button[title^="Split"]');
    await p.until("document.querySelectorAll('.dock-pane').length === 2");
    expect(await sides(p)).toEqual(['MIDI Scope Spectrum [Performance]', '[Log]']);
    expect(await focusedTab(p)).toBe('Instrument pane 2, Log, true');
    await p.click(dockButton('Move Performance to the right side'));
    await p.until(`document.querySelector('${dockButton('Move Performance to the left side')}')`);
    expect(await sides(p)).toEqual(['MIDI Scope [Spectrum]', '[Performance] Log']);

    const heightBefore = await p.eval<number>("document.querySelector('.workbench-dock').offsetHeight");
    // the keyboard resizes (a synthetic pointer does not keep its capture on the separator)
    await p.eval("document.querySelector('.dock-handle').focus()");
    for (let i = 0; i < 3; i++) await p.key('ArrowUp');
    await p.until(`document.querySelector('.workbench-dock').offsetHeight > ${heightBefore}`);
    const height = await p.eval<number>("document.querySelector('.workbench-dock').offsetHeight");
    const splitBefore = await p.eval<number>(
      "Number(document.querySelector('.dock-divider').getAttribute('aria-valuenow'))",
    );
    await p.eval("document.querySelector('.dock-divider').focus()");
    for (let i = 0; i < 2; i++) await p.key('ArrowRight');
    await p.until(`Number(document.querySelector('.dock-divider').getAttribute('aria-valuenow')) > ${splitBefore}`);
    const split = await p.eval<number>("Number(document.querySelector('.dock-divider').getAttribute('aria-valuenow'))");

    await p.reload();
    await p.until("document.querySelectorAll('.dock-pane').length === 2");
    expect(await sides(p)).toEqual(['MIDI Scope [Spectrum]', '[Performance] Log']);
    expect(await p.eval("document.querySelector('.workbench-dock').offsetHeight")).toBe(height);
    expect(await p.eval("Number(document.querySelector('.dock-divider').getAttribute('aria-valuenow'))")).toBe(split);

    await p.click(dockButton('End the split'));
    await p.until("document.querySelectorAll('.dock-pane').length === 1");
    expect(await sides(p)).toEqual(['MIDI Scope [Spectrum] Performance Log']);

    // the right side's only tab goes back: the split ends and the focus follows the tab
    await p.click(byRole('button', 'Split'));
    await p.until(`document.querySelector('[aria-label="Instrument pane 2"]')`);
    await p.click(dockButton('Move Spectrum to the left side'));
    await p.until(`!document.querySelector('[aria-label="Instrument pane 2"]')`);
    expect(await focusedTab(p)).toBe('Instrument pane 1, Spectrum, true');
  });
});

describe('close question', () => {
  test("a close request of a changed workspace asks Save, Don't Save or Cancel; Cancel keeps the window", async () => {
    const p = await page();
    // Open… finds the fake host's saved workspace; Rename… then changes its document
    await p.click(WORKSPACE_BUTTON);
    await p.until(`document.querySelector('${WORKSPACE_MENU}').matches(':popover-open')`);
    await p.eval(`[...document.querySelectorAll('.menu-row')].find((r) => r.textContent.startsWith('Open…')).click()`);
    await p.until(`window.__hostCalls.some((c) => c.cmd === 'workspace_open')`);
    await p.until(`document.querySelector('${WORKSPACE_BUTTON}').textContent.startsWith('Demo')`);
    await p.click(WORKSPACE_BUTTON);
    await p.until(`document.querySelector('${WORKSPACE_MENU}').matches(':popover-open')`);
    await p.eval(`[...document.querySelectorAll('.menu-row')].find((r) => r.textContent.startsWith('Rename')).click()`);
    await p.until("document.querySelector('.workspace-rename input')");
    await p.eval(`(() => {
      const input = document.querySelector('.workspace-rename input');
      input.value = 'Renamed';
      input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    })()`);
    await p.until(`document.querySelector('${WORKSPACE_BUTTON}').textContent.startsWith('Renamed')`);

    const question = closePrompt(
      { mounted: false, slot: false, changed: true, holds: false, name: 'Renamed' },
      'quit',
    )!;
    const choices = "[...document.querySelectorAll('[role=alertdialog] button')].map((b) => b.textContent)";
    await p.closeRequest();
    await p.until(`document.querySelector('[role=alertdialog]')`);
    expect(await p.eval(choices)).toEqual([question.save, question.discard, 'Cancel']);

    // Cancel: the host is told not to quit, and the window stays as it was
    const quits = () => p.calls('workspace_quit');
    await p.eval(
      `[...document.querySelectorAll('[role=alertdialog] button')].find((b) => b.textContent === 'Cancel').click()`,
    );
    await p.until(`window.__hostCalls.some((c) => c.cmd === 'workspace_quit')`);
    expect((await quits()).map((c) => c.args)).toEqual([{ confirm: false }]);
    expect(await p.eval("!!document.querySelector('[role=alertdialog]')")).toBe(false);
    expect(await p.eval(`document.querySelector('${WORKSPACE_BUTTON}').textContent.startsWith('Renamed')`)).toBe(true);

    // Don't Save: the host may quit
    await p.closeRequest();
    await p.until(`document.querySelector('[role=alertdialog]')`);
    await p.eval(
      `[...document.querySelectorAll('[role=alertdialog] button')].find((b) => b.textContent === ${JSON.stringify(question.discard)}).click()`,
    );
    await p.until(`window.__hostCalls.filter((c) => c.cmd === 'workspace_quit').length === 2`);
    expect((await quits()).map((c) => c.args)).toEqual([{ confirm: false }, { confirm: true }]);
  });
});

describe('settings', () => {
  test('a click on the section index scrolls to the section and marks it; scrolling back marks the first', async () => {
    const p = await page('page=emulator&symbolReleases', [1100, 700]);
    await p.click('nav button[aria-label=Settings]');
    await p.until("!!document.querySelector('.settings-page:not([hidden]) #settings-symbols')");
    const current = () =>
      p.eval<string>("document.querySelector('.settings-nav a[aria-current=true]')?.textContent ?? ''");
    expect(await current()).toBe('Appearance');
    await p.click('.settings-nav a[href="#settings-symbols"]');
    await p.until("document.querySelector('.settings-page').scrollTop > 200");
    await p.until("document.querySelector('.settings-nav a[aria-current=true]')?.textContent === 'Symbols'");
    await p.click('.settings-nav a[href="#settings-layout"]');
    await p.until("document.querySelector('.settings-nav a[aria-current=true]')?.textContent === 'Layout'");
    await p.eval("document.querySelector('.settings-page').scrollTo({ top: 0 })");
    await p.until("document.querySelector('.settings-nav a[aria-current=true]')?.textContent === 'Appearance'");
  });

  test('the Default modules list opens above the page: inside the viewport and on top of the settings card', async () => {
    const p = await page('page=emulator', [1100, 700]);
    await p.click('nav button[aria-label=Settings]');
    const button = '.settings-page:not([hidden]) .defmods-btn';
    await p.until(`document.querySelector('${button}') && !document.querySelector('${button}').disabled`);
    await p.click(button);
    const list = ".defmods-pop[aria-label='Default modules']";
    await p.until(
      `document.querySelector("${list}")?.matches(':popover-open') && document.querySelector("${list}").querySelector('.defmods-row')`,
    );
    const visible = await p.eval<boolean>(`(() => {
      const el = document.querySelector("${list}");
      const r = el.getBoundingClientRect();
      const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      return r.width > 0 && r.height > 0 && r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && !!top && el.contains(top);
    })()`);
    expect(visible).toBe(true);
  });
});
