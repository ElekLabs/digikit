// Level integration: the main window, the Log drawer and the Reload menu under the failure banners, as pictures against checked-in
// baselines (snapshot.ts holds the comparison and the update command). Regressions of layout and stacking show here at once: the drawer
// resizing the page, a menu painted under a banner.
import { afterAll, beforeAll, test } from 'vitest';
import { byRole, byTestId, startPreview, type Preview } from './preview';
import { expectScreenshot, freeze } from './snapshot';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview.stop());

const SIZE: [number, number] = [1440, 900];
/** The module pages in the pictures. */
const MODULE_PAGES = ['Boot Screen', 'Boot Settings', 'Mantra', 'Project Manager', 'Shortcut Manager'];

async function page(query: string) {
  const p = await preview.newPage(SIZE);
  await p.openClean(query);
  await p.workspaceOpen();
  // each module page comes to the sidebar when its file has loaded, in any order; a failed start has none
  if (!query.includes('boot=failed'))
    await p.until(
      `${JSON.stringify(MODULE_PAGES)}.every((name) => document.body.innerText.includes(name))`,
      'the module pages',
    );
  await freeze(p);
  return p;
}

test('the main window', async () => {
  const p = await page('page=emulator');
  await expectScreenshot(p, 'main-window');
});

test('the Log drawer open', async () => {
  const p = await page('page=emulator');
  await p.key('j', { shortcut: true });
  await p.until(`!!${byTestId('instrument-dock')}`);
  await expectScreenshot(p, 'log-drawer');
});

test('the Reload menu open under the start-failed banners', async () => {
  const p = await page('page=emulator&boot=failed');
  await p.until(`document.querySelectorAll('[data-testid="notice"]').length > 0`, 'the banners');
  await p.pointerClick(byRole('button', 'Reload options'));
  await p.until(`${byRole('menu', 'Reload options')}`);
  await expectScreenshot(p, 'reload-menu-banners');
});
