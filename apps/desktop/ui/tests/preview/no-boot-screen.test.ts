// Level integration: after the first paint the root boot screen ("Starting…") never comes back. A page that reads a pending resource
// without a Suspense of its own suspends the root, and the whole window shows the boot screen for a moment. Only a real page shows that.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

test('real clicks through every sidebar page never show the boot screen', async () => {
  const p = await preview.newPage();
  await p.openClean('page=emulator');
  await p.until("document.querySelector('.sidebar .side')");
  await p.eval(`(() => {
    window.__boot = [];
    const seen = () => document.querySelector('.boot, [aria-label="Starting digikit"]');
    new MutationObserver(() => {
      if (seen()) window.__boot.push(window.__current ?? '?');
    }).observe(document.body, { childList: true, subtree: true });
  })()`);
  const names = await p.eval<string[]>(
    "[...document.querySelectorAll('.sidebar .side:not(.about-link)')].map((b) => b.getAttribute('aria-label'))",
  );
  expect(names.length).toBeGreaterThan(3);
  for (const round of [0, 1]) {
    for (const name of round ? [...names].reverse() : names) {
      const selector = `.sidebar .side[aria-label=${JSON.stringify(name)}]`;
      await p.eval(`window.__current = ${JSON.stringify(name)}`);
      await p.click(selector);
      await p.until(`document.querySelector(${JSON.stringify(selector)})?.getAttribute('aria-current') === 'page'`);
      await p.eval('new Promise((done) => setTimeout(done, 300))');
    }
  }
  expect(await p.eval<string[]>('window.__boot')).toEqual([]);
});
