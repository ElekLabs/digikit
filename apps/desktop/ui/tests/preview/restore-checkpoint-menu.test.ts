// Level integration: a real click on a Reload menu item while the status polls. The menu is rebuilt on every status change; a row must
// stay in the page under the pointer, or the click lands on a removed node and nothing happens.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

// the first check of the Reload menu is Restore checkpoint
const ROW = '.menu[aria-label="Reload options"] button.menu-row[role="menuitemcheckbox"]';
const checked = (p: { eval<T>(js: string): Promise<T> }) =>
  p.eval<string>(`document.querySelector(${JSON.stringify(ROW)}).getAttribute('aria-checked')`);

test('Restore checkpoint in the Reload menu toggles on a click while the status updates', async () => {
  const p = await preview.newPage();
  await p.openClean('page=emulator');
  await p.workspaceOpen();
  await p.until(`!document.querySelector('.reload-split .split-main').disabled`);
  await p.click('.reload-split .split-caret');
  await p.until(`document.querySelector(${JSON.stringify(ROW)})`);
  // the row the pointer is on is the row the click lands on, across status ticks
  await p.eval(`window.__row = document.querySelector(${JSON.stringify(ROW)})`);
  const was = await checked(p);
  await new Promise((r) => setTimeout(r, 1500));
  expect(await p.eval<boolean>(`window.__row === document.querySelector(${JSON.stringify(ROW)})`)).toBe(true);
  await p.click(ROW);
  // the click closes the menu: open it again to read the new state
  await p.until(`!document.querySelector('.menu-popover:popover-open')`);
  await p.click('.reload-split .split-caret');
  await p.until(
    `document.querySelector(${JSON.stringify(ROW)})?.getAttribute('aria-checked') !== ${JSON.stringify(was)}`,
  );
});
