import type { JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import { expect, test } from 'vitest';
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
