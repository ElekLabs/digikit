import type { JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import { expect, test, vi } from 'vitest';
import {
  createPersister,
  mergeRequests,
  persistLabel,
  type JobOutcome,
  type PersistRequest,
} from '../src/workspace-persister';

const request = (patch: Partial<PersistRequest> = {}): PersistRequest => ({
  target: 'folder',
  capture: 'none',
  quiet: false,
  background: false,
  ...patch,
});
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
const handle = {} as JobHandle;

/** A persister on a fake job runner and a fake write that the test finishes by hand. */
function setup(outcome: () => JobOutcome = () => 'done') {
  const writes: { request: PersistRequest; finish: () => void; fail: (e: Error) => void }[] = [];
  const jobs: string[] = [];
  const persister = createPersister({
    write: (r) => new Promise<void>((resolve, reject) => writes.push({ request: r, finish: resolve, fail: reject })),
    job: async (_request, label, work) => {
      jobs.push(label);
      const result = outcome();
      if (result !== 'done') return result;
      try {
        await work(handle);
        return 'done';
      } catch {
        return 'failed';
      }
    },
  });
  return { persister, writes, jobs };
}

test('one persist runs at a time, and requests made meanwhile collapse into one follow-up that asks for what they asked', async () => {
  const { persister, writes, jobs } = setup();
  const first = persister.persist(request({ target: 'working', capture: 'overlay', quiet: true, background: true }));
  await settle();
  const second = persister.persist(request({ target: 'working', capture: 'overlay', quiet: true, background: true }));
  const third = persister.persist(request({ capture: 'snapshot' }));
  await settle();
  expect(writes, 'nothing starts while the first runs').toHaveLength(1);
  writes[0]!.finish();
  await settle();
  expect(writes).toHaveLength(2);
  expect(writes[1]!.request).toEqual(request({ capture: 'snapshot' }));
  writes[1]!.finish();
  expect(await Promise.all([first, second, third])).toEqual([true, true, true]);
  expect(jobs).toEqual(['Autosaving workspace', 'Saving checkpoint']);
  expect(persister.busy()).toBe(false);
});

test('a request after the persist ended starts a persist of its own', async () => {
  const { persister, writes } = setup();
  const one = persister.persist(request());
  await settle();
  writes[0]!.finish();
  await one;
  void persister.persist(request());
  await settle();
  expect(writes).toHaveLength(2);
});

test('a failed write fails the persists that waited for it, keeps no request behind it, and the next request runs', async () => {
  const { persister, writes } = setup();
  const first = persister.persist(request());
  await settle();
  const waiting = persister.persist(request({ capture: 'overlay' }));
  writes[0]!.fail(new Error('disk full'));
  expect(await first).toBe(false);
  expect(await waiting).toBe(false);
  await settle();
  expect(writes, 'the follow-up was not kept').toHaveLength(1);
  expect(persister.busy()).toBe(false);
  void persister.persist(request());
  await settle();
  expect(writes).toHaveLength(2);
});

test('a persist that cannot start as a job (the app is busy) writes nothing and answers false', async () => {
  const { persister, writes } = setup(() => 'busy');
  expect(await persister.persist(request())).toBe(false);
  expect(writes).toHaveLength(0);
});

test('an exclusive step waits for the persist that runs and holds later requests as one follow-up after it', async () => {
  const { persister, writes } = setup();
  void persister.persist(request());
  await settle();
  const order: string[] = [];
  let release!: () => void;
  const exclusive = persister.exclusive(async () => {
    order.push('exclusive');
    await new Promise<void>((resolve) => (release = resolve));
  });
  await settle();
  expect(order, 'the persist still runs').toEqual([]);
  writes[0]!.finish();
  await settle();
  expect(order).toEqual(['exclusive']);
  void persister.persist(request({ capture: 'overlay' }));
  void persister.persist(request({ capture: 'snapshot' }));
  await settle();
  expect(writes, 'held back').toHaveLength(1);
  release();
  await exclusive;
  await settle();
  expect(writes).toHaveLength(2);
  expect(writes[1]!.request.capture).toBe('snapshot');
});

test('a write to the folder covers one to the working folder, the larger capture covers the smaller, and a quiet background request stays so only when all are', () => {
  const merged = mergeRequests(
    request({ target: 'working', capture: 'overlay', quiet: true, background: true }),
    request({ capture: 'none' }),
  );
  expect(merged).toEqual(request({ capture: 'overlay' }));
  expect(persistLabel(request({ target: 'working' }))).toBe('Autosaving workspace');
  expect(persistLabel(request())).toBe('Saving workspace');
  expect(persistLabel(request({ capture: 'overlay' }))).toBe('Saving checkpoint');
});

test('a persist asked during an exclusive run answers when its own write is done, and a failed one answers false', async () => {
  const { persister, writes } = setup();
  let release!: () => void;
  const exclusive = persister.exclusive(() => new Promise<void>((resolve) => (release = resolve)));
  await settle();
  const asked = persister.persist(request({ capture: 'overlay' }));
  let answer: boolean | undefined;
  void asked.then((ok) => (answer = ok));
  release();
  await exclusive;
  await settle();
  expect(writes, 'the follow-up writes after the exclusive run').toHaveLength(1);
  expect(answer, 'nothing was written yet').toBeUndefined();
  writes[0]!.fail(new Error('disk'));
  expect(await asked).toBe(false);
});

test('exclusive runs go one at a time, in the order asked', async () => {
  const { persister } = setup();
  const order: string[] = [];
  const releases: (() => void)[] = [];
  const run = (name: string) =>
    persister.exclusive(async () => {
      order.push(`${name} start`);
      await new Promise<void>((resolve) => releases.push(resolve));
      order.push(`${name} end`);
    });
  const first = run('a');
  const second = run('b');
  await settle();
  expect(order).toEqual(['a start']);
  releases[0]!();
  await first;
  await settle();
  expect(order).toEqual(['a start', 'a end', 'b start']);
  releases[1]!();
  await second;
  expect(order.at(-1)).toBe('b end');
});

test('a failed exclusive run does not stop the next one', async () => {
  const { persister } = setup();
  await expect(persister.exclusive(() => Promise.reject(new Error('copy')))).rejects.toThrow('copy');
  expect(await persister.exclusive(async () => 'ok')).toBe('ok');
});

test('idleWithin answers true when the persist ends in time and false after the limit, and never stops the write', async () => {
  vi.useFakeTimers();
  try {
    const { persister, writes } = setup();
    expect(await persister.idleWithin(1000), 'nothing runs').toBe(true);
    const asked = persister.persist(request());
    await vi.advanceTimersByTimeAsync(0);
    const waited = persister.idleWithin(30_000);
    await vi.advanceTimersByTimeAsync(29_999);
    writes[0]!.finish();
    expect(await waited).toBe(true);
    await asked;
    void persister.persist(request());
    await vi.advanceTimersByTimeAsync(0);
    const slow = persister.idleWithin(30_000);
    await vi.advanceTimersByTimeAsync(30_000);
    expect(await slow).toBe(false);
    expect(persister.busy(), 'the write goes on').toBe(true);
    writes[1]!.finish();
    await persister.idle();
  } finally {
    vi.useRealTimers();
  }
});
