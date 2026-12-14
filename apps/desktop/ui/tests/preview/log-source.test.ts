// Level integration: the Log's Source menu moves to a source and back to All, with the shown entries following, and its options stay
// the same elements while the log changes (a native list that is open loses its choice when its options are replaced under it).
import { afterAll, beforeAll, expect, test } from 'vitest';
import { byRole, byTestId, startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview?.stop());

// the Source value of a module the emulator has loaded (originKey in src/log/log-core.ts); which modules the fake host's card loads varies
const EMULATOR_MODULE_PREFIX = 'emulator:mod:';
const SOURCE = byRole('combobox', 'Source', { within: byTestId('log-drawer') });
const LOG_BUTTON = byRole('button', 'Log', { within: byTestId('status-bar') });

test('the Source menu keeps its options and goes from transfer back to All', async () => {
  const p = await preview.newPage();
  await p.openClean('page=emulator');
  await p.workspaceOpen();
  await p.click(LOG_BUTTON);
  await p.click(LOG_BUTTON);
  await p.until(`${SOURCE}`);
  const header = () => p.eval<string>(`${byTestId('log-count')}.textContent`);
  const value = () => p.eval<string>(`${SOURCE}.value`);
  // a native select's popup is not in the page: choose as the browser does, set the option and fire the change
  const choose = (next: string) =>
    p.eval(`(() => {
      const el = ${SOURCE};
      el.value = ${JSON.stringify(next)};
      el.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
  // the Source menu is rebuilt while the emulator's runtime joins it (its group lists the runtime and then its modules): mark the
  // options once the group lists a loaded module (after all, emulator and runtime), then only entries come
  await p.until(
    `[...${SOURCE}.querySelectorAll('optgroup[label=Emulator] option')].some((o) => o.value.startsWith(${JSON.stringify(EMULATOR_MODULE_PREFIX)}))`,
  );
  // the options present now: the log may add a source while the test runs, but these elements must stay in the list
  await p.eval(`window.__options = [...${SOURCE}.options]`);
  const all = await header();
  await choose('transfer');
  await p.until(`${SOURCE}.value === 'transfer'`);
  const transfer = await header();
  await choose('all');
  await p.until(`${SOURCE}.value === 'all'`);
  expect(await value()).toBe('all');
  // All shows every entry again (the header counts without "of"); the log may have taken an entry meanwhile, so not the same number
  const back = await header();
  expect(back).toMatch(/^\d+ entries$/);
  expect(Number.parseInt(back)).toBeGreaterThanOrEqual(Number.parseInt(all));
  expect(transfer).not.toBe(all);
  expect(await p.eval<boolean>(`window.__options.every((o) => ${SOURCE}.contains(o))`)).toBe(true);
});
