// Level integration: after the first paint the root boot screen ("Starting…") never comes back. A page that reads a pending resource
// without a Suspense of its own suspends the root, and the whole window shows the boot screen for a moment. Only a real page shows that.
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

test('real clicks through every sidebar page never show the boot screen', async () => {
  const p = await preview.newPage();
  await p.openClean('page=emulator');
  await p.until(`${byRole('button', 'Transfer', { within: PAGES })}`);
  await p.eval(`(() => {
    window.__boot = [];
    const seen = () => ${BOOT};
    new MutationObserver(() => {
      if (seen()) window.__boot.push(window.__current ?? '?');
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
      await p.eval(`window.__current = ${JSON.stringify(name)}`);
      await p.click(page);
      await p.until(`${page}?.getAttribute('aria-current') === 'page'`);
      await p.eval('new Promise((done) => setTimeout(done, 300))');
    }
  }
  expect(await p.eval<string[]>('window.__boot')).toEqual([]);
});
