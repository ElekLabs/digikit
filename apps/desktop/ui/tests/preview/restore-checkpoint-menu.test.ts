// Level integration: a real click on a Reload menu item while the status polls. The menu is rebuilt on every status change; a row must
// stay in the page under the pointer, or the click lands on a removed node and nothing happens.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { byRole, startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

const RELOAD = byRole('button', /^Reload(?! options)/);
const ARROW = byRole('button', 'Reload options');
const ROW = byRole('menuitemcheckbox', /^Restore checkpoint/, { within: byRole('menu', 'Reload options') });
const checked = (p: { eval<T>(js: string): Promise<T> }) => p.eval<string>(`${ROW}.getAttribute('aria-checked')`);

test('Restore checkpoint in the Reload menu toggles on a click while the status updates', async () => {
  const p = await preview.newPage();
  // a workspace with an emulator: the choice is that workspace's, and is grey without one
  await p.openClean('page=emulator&setup=1');
  await p.workspaceOpen();
  await p.until(`!${RELOAD}.disabled`);
  await p.click(ARROW);
  await p.until(`${ROW}`);
  // the row the pointer is on is the row the click lands on, across status ticks
  await p.eval(`window.__row = ${ROW}`);
  const was = await checked(p);
  await new Promise((r) => setTimeout(r, 1500));
  expect(await p.eval<boolean>(`window.__row === ${ROW}`)).toBe(true);
  await p.click(ROW);
  // the click closes the menu: open it again to read the new state
  await p.until(`!${byRole('menu')}`);
  await p.click(ARROW);
  await p.until(`${ROW}?.getAttribute('aria-checked') !== ${JSON.stringify(was)}`);
});
