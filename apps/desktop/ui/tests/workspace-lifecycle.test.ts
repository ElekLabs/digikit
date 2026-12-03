import { createRoot } from 'solid-js';
import { expect, test } from 'vitest';
import { begin, createLifecycle, finish } from '../src/workspace-lifecycle';

test('an open or a close starts only where it is allowed; a close of nothing has nothing to do', () => {
  expect(begin('closed', 'open')).toBe('opening');
  expect(begin('open', 'open'), 'an open replaces an open workspace').toBe('opening');
  expect(begin('open', 'close')).toBe('closing');
  expect(begin('closed', 'close')).toBeUndefined();
  for (const busy of ['opening', 'closing'] as const) {
    expect(begin(busy, 'open')).toBeUndefined();
    expect(begin(busy, 'close')).toBeUndefined();
  }
  expect(finish('closed', 'open', true)).toBe('open');
  expect(finish('open', 'close', true)).toBe('closed');
  expect(finish('open', 'open', false), 'a failed open leaves the old workspace').toBe('open');
  expect(finish('closed', 'open', false)).toBe('closed');
});

test('the owner runs a step in its state, refuses one that is asked meanwhile, and a thrown or cancelled step leaves the state as it was', async () => {
  const life = createRoot(createLifecycle);
  expect(life.state()).toBe('closed');
  let release!: () => void;
  const opening = life.run('open', async () => {
    await new Promise<void>((resolve) => (release = resolve));
    return true;
  });
  expect(life.state()).toBe('opening');
  let ran = false;
  expect(await life.run('close', async () => (ran = true)), 'refused while opening').toBe(false);
  expect(ran).toBe(false);
  release();
  expect(await opening).toBe(true);
  expect(life.state()).toBe('open');
  expect(life.isOpen()).toBe(true);
  expect(await life.run('close', async () => false), 'cancelled').toBe(false);
  expect(life.state()).toBe('open');
  await expect(
    life.run('close', async () => {
      throw new Error('boom');
    }),
  ).rejects.toThrow('boom');
  expect(life.state()).toBe('open');
  expect(await life.run('close', async () => true)).toBe(true);
  expect(life.state()).toBe('closed');
});

test('a workspace opened inside an open step is open even when the step then fails', async () => {
  const life = createRoot(createLifecycle);
  await expect(
    life.run('open', async () => {
      life.opened();
      throw new Error('start failed');
    }),
  ).rejects.toThrow();
  expect(life.state()).toBe('open');
});
