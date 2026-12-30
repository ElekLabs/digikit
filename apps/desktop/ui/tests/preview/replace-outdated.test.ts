// Level integration: a card whose modules are built for an older runtime (`?card=old`): Replace selects them in the Library, and Install counts them.
import { afterAll, beforeAll, expect, test } from 'vitest';
import { byRole, startPreview, type Preview } from './preview';

let preview: Preview;
beforeAll(async () => {
  preview = await startPreview();
});
afterAll(() => preview.stop());

test('Replace selects the out-of-date modules and Install counts them', async () => {
  const p = await preview.newPage();
  await p.openClean('page=transfer&card=old');
  const replace = byRole('button', 'Replace');
  await p.until(`${replace} && !(${replace}).disabled`);
  await p.click(replace);
  const ticked = `${byRole('checkbox', /^Install /).all}.filter((x) => x.checked).length`;
  await p.until(`${ticked} > 0`);
  const n = await p.eval<number>(ticked);
  await p.until(`${byRole('button', `Install (${n})`)}`);
  expect(await p.eval<boolean>(`(${byRole('switch', 'load at boot')}).checked`)).toBe(true);
});
