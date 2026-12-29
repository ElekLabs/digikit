import { createRoot } from 'solid-js';
import { expect, test } from 'vitest';
import { holdReload } from '../../src/startup/held-reload';

test('a reload is held until the user agrees, and several requests share the release', async () => {
  let listener!: () => Promise<void>;
  const hold = createRoot(() => holdReload((_event, run) => (listener = run)));
  expect(hold.held()).toBe(false);
  let released = 0;
  const first = listener().then(() => released++);
  const second = listener().then(() => released++);
  expect(hold.held()).toBe(true);
  await Promise.resolve();
  expect(released).toBe(0);
  hold.reload();
  await Promise.all([first, second]);
  expect(released).toBe(2);
});
