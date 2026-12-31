// Level integration: after the first paint the boot screen ("Starting…") never comes back. A page that reads a pending resource
// replaces the whole page area with "Loading…" for a moment (the outlet's Suspense). Only a real page shows that.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { byRole, byTestId, startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

const PAGES = byRole('navigation', 'Pages');
// any boot screen: the page's first paint (index.html) and the app's own loading screen both carry the test id
const BOOT = byTestId('boot-screen');
// what each sidebar page shows as its own content; any other entry is a module page
const CONTENT: Record<string, string> = {
  Device: '[data-testid="device-stage"]',
  DSP: 'main[aria-label="DSP"]',
  Explore: 'section[aria-label="Explore firmware"]',
  Transfer: 'section[aria-label="Transfer"]',
  Files: 'section[aria-label="Files"]',
  Firmware: 'section[aria-label="Firmware"]',
  Settings: 'main[aria-label="Settings"]',
};
const MODULE_PAGE = '[data-testid="page-content"] > main:not([aria-label])';
// in the page: whether a mutation record shows the outlet's "Loading…" fallback taking over the page area
const FELL_BACK = `(record) => record.target.dataset?.testid === 'page-content' &&
  [...record.addedNodes].some((n) => n.nodeType === 1 && n.getAttribute('role') === 'status' && n.textContent.trim() === 'Loading…')`;

test('real clicks through every sidebar page never show the boot screen', async () => {
  const p = await preview.newPage();
  await p.openClean('page=emulator');
  await p.until(`${byRole('button', 'Transfer', { within: PAGES })}`);
  await p.eval(`(() => {
    window.__boot = [];
    window.__lost = [];
    const seen = () => ${BOOT};
    const fellBack = ${FELL_BACK};
    // the faceplate stays mounted on every page: its removal means the page area was replaced
    const stage = document.querySelector('[data-testid="device-stage"]');
    new MutationObserver((records) => {
      if (seen()) window.__boot.push(window.__current ?? '?');
      if (records.some((r) => fellBack(r) || [...r.removedNodes].some((n) => n.contains(stage))))
        window.__lost.push(window.__current ?? '?');
    }).observe(document.body, { childList: true, subtree: true });
  })()`);
  // every page button of the sidebar: not its fold arrow, not About (a dialog, not a page)
  const names = await p.eval<string[]>(
    `${byRole('button', /^(?!About$|Fold sidebar$|Expand sidebar$).+/, { within: PAGES }).all}.map((b) => b.getAttribute('aria-label'))`,
  );
  expect(names.length).toBeGreaterThan(3);
  for (const round of [0, 1]) {
    for (const name of round ? [...names].reverse() : names) {
      const page = byRole('button', name, { within: PAGES });
      await p.eval(`window.__current = ${JSON.stringify(`${round}:${name}`)}`);
      await p.click(page);
      await p.until(`${page}?.getAttribute('aria-current') === 'page'`);
      await p.until(
        `document.querySelector(${JSON.stringify(CONTENT[name] ?? MODULE_PAGE)})?.getClientRects().length`,
        `the content of the ${name} page`,
      );
    }
  }
  expect(await p.eval<string[]>('window.__boot')).toEqual([]);
  // a page may load lazily once, on its first visit (round 0)
  const lost = await p.eval<string[]>('window.__lost');
  expect(lost.filter((at, i) => !(at.startsWith('0:') && lost.indexOf(at) === i))).toEqual([]);
});

test('the logo shows at the first start of a window and never on a reload', async () => {
  const p = await preview.newPage();
  // runs before the page's own scripts in every document: every mutation and frame counts
  await p.cdp.send('Page.addScriptToEvaluateOnNewDocument', {
    source: `(() => {
      window.__logo = false;
      const look = () => {
        if (${byTestId('boot-logo')}?.getClientRects().length) window.__logo = true;
      };
      new MutationObserver(look).observe(document, { childList: true, subtree: true });
      const frame = () => { look(); requestAnimationFrame(frame); };
      requestAnimationFrame(frame);
    })()`,
  });
  // `open`, not `openClean`: that one loads the app once before, which is already the window's first start
  await p.open('page=emulator');
  expect(await p.eval('window.__logo')).toBe(true);
  await p.reload();
  expect(await p.eval('window.__logo')).toBe(false);
});

test('the DSP recording dialog loads and switches input while the page stays mounted', async () => {
  const p = await preview.newPage();
  await p.openClean('page=remote');
  await p.workspaceOpen();
  // an earlier run's journal: the panel offers Restore, and a restore reads the panel's data again
  await p.eval(
    `localStorage.setItem('dsp.targetTest.project', JSON.stringify({ testSlot: -1, device: 'other', originalSlot: 0, slots: [] }))`,
  );
  // as after a restart of the app in the middle of a run
  await p.reload();
  await p.workspaceOpen();
  const dsp = byRole('button', 'DSP', { within: PAGES });
  await p.click(dsp);
  await p.until(`${dsp}?.getAttribute('aria-current') === 'page'`);
  const module = byRole('combobox', /^Module/);
  await p.until(`${module}?.querySelector('option[value="acme/send-effect"]')`);
  // every record counts, so a node that is added or removed only for a moment is seen
  await p.eval(`(() => {
    window.__seen = [];
    const boot = '[data-testid="boot-screen"]';
    const kept = {
      sidebar: ${PAGES},
      titleBar: ${byRole('button', 'Workspace')},
      page: document.querySelector('main[aria-label="DSP"]'),
    };
    const fellBack = ${FELL_BACK};
    new MutationObserver((records) => {
      if (records.some(fellBack)) window.__seen.push('page fallback');
      // once the panel's data is in, a change keeps it on screen
      if (window.__loaded) {
        const text = document.querySelector('dialog.dsp-record')?.textContent ?? '';
        if (text.includes('Reading your project…') || !text.includes('An earlier run left')) window.__seen.push('panel content');
      }
      for (const record of records) {
        for (const node of record.addedNodes)
          if (node.nodeType === 1 && (node.matches(boot) || node.querySelector(boot))) window.__seen.push('boot screen');
        for (const node of record.removedNodes)
          for (const [name, element] of Object.entries(kept)) if (node.contains(element)) window.__seen.push(name);
      }
    }).observe(document.body, { childList: true, characterData: true, subtree: true });
    const select = ${module};
    select.value = 'acme/send-effect';
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  // the header names the project that is not loaded, and leads to the offer
  await p.click(byRole('button', /^Your project .* is not loaded$/));

  const restore = byRole('button', /^Restore original project/);
  const panel = `document.querySelector('[aria-label="Target test"]')`;
  const ready = `${restore} && !${restore}.disabled`;
  // every wait also ends on a recorded loss, so that the failure names it and not the control that went with it
  const until = async (condition: string) => {
    await p.until(`window.__seen.length || (${condition})`, condition);
    expect(await p.eval('window.__seen'), 'the boot screen came back, or the shell, page or content was lost').toEqual(
      [],
    );
  };
  const loaded = `${ready} && !${panel}.textContent.includes('Checking modules') && !${panel}.textContent.includes('Reading your project…')`;
  await until(loaded);
  await p.eval('window.__loaded = true');
  await p.click(restore);
  await until(`document.querySelector('dialog.dsp-record')?.textContent.includes('Did not load your project')`);
  await until(loaded);
  await p.eval('window.__loaded = false');

  const input = byRole('button', 'USB audio input');
  await p.click(input);
  await p.click(byRole('menuitemcheckbox', 'Off'));
  await until(`document.body.textContent.includes('USB audio is off')`);
  await p.click(input);
  await p.click(byRole('menuitemcheckbox', 'Elektron Digitone II'));
  await until(loaded);
});
