// Level integration: the Log's Source menu moves to a source and back to All, with the shown entries following, and its options stay
// the same elements while the log changes (a native list that is open loses its choice when its options are replaced under it).
import { afterAll, beforeAll, expect, test } from 'vitest';
import { startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

const SOURCE = '.log-drawer select[aria-label="Source"]';

test('the Source menu keeps its options and goes from transfer back to All', async () => {
  const p = await preview.newPage();
  await p.openClean('page=emulator');
  await p.workspaceOpen();
  await p.click('.statusbar button[title="Show the Log"]');
  await p.click('.statusbar button[title="Show the Log"]');
  await p.until(`document.querySelector(${JSON.stringify(SOURCE)})`);
  const header = () => p.eval<string>(`document.querySelector('.log-drawer .count').textContent`);
  const value = () => p.eval<string>(`document.querySelector(${JSON.stringify(SOURCE)}).value`);
  // a native select's popup is not in the page: choose as the browser does, set the option and fire the change
  const choose = (next: string) =>
    p.eval(`(() => {
      const el = document.querySelector(${JSON.stringify(SOURCE)});
      el.value = ${JSON.stringify(next)};
      el.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
  const options = `[...document.querySelector(${JSON.stringify(SOURCE)}).options]`;
  const marked = await p.eval<number>(`${options}.filter((o) => (o.dataset.kept = '1')).length`);
  const all = await header();
  await choose('transfer');
  await p.until(`document.querySelector(${JSON.stringify(SOURCE)}).value === 'transfer'`);
  const transfer = await header();
  await choose('all');
  await p.until(`document.querySelector(${JSON.stringify(SOURCE)}).value === 'all'`);
  expect(await value()).toBe('all');
  // All shows every entry again (the header counts without "of"); the log may have taken an entry meanwhile, so not the same number
  const back = await header();
  expect(back).toMatch(/^\d+ entries$/);
  expect(Number.parseInt(back)).toBeGreaterThanOrEqual(Number.parseInt(all));
  expect(transfer).not.toBe(all);
  // every option marked at the start is still the same element; options the module list adds later are new ones
  expect(await p.eval<number>(`${options}.filter((o) => o.dataset.kept).length`)).toBe(marked);
});
