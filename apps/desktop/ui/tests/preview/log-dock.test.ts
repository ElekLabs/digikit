// Level integration: the status bar's Log opens the dock under the page that is open and never changes the page.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { byRole, byTestId, startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

const LOG_BUTTON = byRole('button', 'Log', { within: byTestId('status-bar') });
const LOG_PANEL = byTestId('log-drawer');

for (const name of ['Transfer', 'Files']) {
  test(`the status bar Log opens the Log on the ${name} page and the page stays`, async () => {
    const p = await preview.newPage();
    await p.openClean('page=emulator');
    await p.workspaceOpen();
    const side = byRole('button', name, { within: byRole('navigation', 'Pages') });
    await p.click(side);
    await p.until(`${side}?.getAttribute('aria-current') === 'page'`);
    expect(await p.eval<boolean>(`!!${LOG_PANEL}`)).toBe(false);
    await p.click(LOG_BUTTON);
    await p.until(`${LOG_PANEL}`);
    expect(await p.eval<string>(`${side}.getAttribute('aria-current')`)).toBe('page');
    // the dock sits below the page content, not over it
    expect(
      await p.eval<boolean>(`(() => {
        const dock = ${byTestId('instrument-dock')}.getBoundingClientRect();
        const content = ${byTestId('page-content')}.getBoundingClientRect();
        return content.bottom <= dock.top + 1;
      })()`),
    ).toBe(true);
  });
}
