// Level integration: a card whose modules are built for an older runtime (`?card=old`): Replace writes them at once, and no Install is asked.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { byRole, startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview.stop());

test('Replace writes what the out-of-date line counts, and selects nothing', async () => {
  const p = await preview.newPage();
  await p.openClean('page=transfer&card=old');
  const replace = byRole('button', 'Replace');
  const line = `((${replace})?.parentElement.querySelector('span').textContent ?? '')`;
  await p.until(`${replace} && !(${replace}).disabled`);
  const before = await p.eval<string>(line);
  expect(before).toBe('9 modules are out of date. 2 are not in the Library.');
  await p.click(replace);
  // what is left cannot be written from the Library, so Replace has nothing to do
  await p.until(`(${replace})?.disabled && ${line} !== ${JSON.stringify(before)}`);
  expect(await p.eval<string>(line)).toBe('2 modules are out of date. 2 are not in the Library.');
  expect(await p.eval<number>(`${byRole('checkbox', /^Install /).all}.filter((x) => x.checked).length`)).toBe(0);
});
