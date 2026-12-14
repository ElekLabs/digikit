// Level integration: the status bar's Log opens the dock under the page that is open and never changes the page.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

const LOG_BUTTON = '.statusbar button[title="Show the Log"]';
const LOG_PANEL = '.log-drawer';

for (const name of ['Transfer', 'Files']) {
  test(`the status bar Log opens the Log on the ${name} page and the page stays`, async () => {
    const p = await preview.newPage();
    await p.openClean('page=emulator');
    await p.workspaceOpen();
    const side = `.sidebar .side[aria-label=${JSON.stringify(name)}]`;
    await p.click(side);
    await p.until(`document.querySelector(${JSON.stringify(side)})?.getAttribute('aria-current') === 'page'`);
    expect(await p.eval<boolean>(`!!document.querySelector(${JSON.stringify(LOG_PANEL)})`)).toBe(false);
    await p.click(LOG_BUTTON);
    await p.until(`document.querySelector(${JSON.stringify(LOG_PANEL)})`);
    expect(await p.eval<string>(`document.querySelector(${JSON.stringify(side)}).getAttribute('aria-current')`)).toBe(
      'page',
    );
    // the dock sits below the page content, not over it
    expect(
      await p.eval<boolean>(`(() => {
        const dock = document.querySelector('.workbench-dock').getBoundingClientRect();
        const content = document.querySelector('.content').getBoundingClientRect();
        return content.bottom <= dock.top + 1;
      })()`),
    ).toBe(true);
  });
}
