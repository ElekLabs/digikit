// The transitions of `LiveRun` over a fake source: what each command and each event of the target leads to, and that a session is always closed.
import { describe, expect, test } from 'vitest';
import { createCodeNames } from '../src/live/code-names.ts';
import { createLiveRun, type LiveRunState } from '../src/live/live-run.ts';
import type { LiveReading, LiveSource } from '../src/live/live-source.ts';

function harness() {
  const log: string[] = [];
  const world = {
    subject: 'emulator 1' as string | undefined,
    refuses: undefined as string | undefined,
    next: { samples: [], ran: [] } as LiveReading | { lost: string } | Error,
    open: 0,
    table: 'a',
  };
  let due: (() => void) | undefined;
  const source: LiveSource = {
    processor: 'main',
    async open() {
      if (world.refuses) throw new Error(world.refuses);
      log.push('open');
      world.open++;
      return {
        measures: () => ({ cpus: ['coldfire'], share: 'sampled', ran: true, calls: true }),
        notes: () => [],
        async read() {
          if (world.next instanceof Error) throw world.next;
          return world.next;
        },
        cost: async (setting) => void log.push(`cost ${setting?.interval}`),
        watch: async (entry) => void log.push(`watch ${entry}`),
        async close() {
          log.push('close');
          world.open--;
        },
      };
    },
  };
  const run = createLiveRun({
    sources: async () => [source],
    names: async () => createCodeNames({ ours: async () => ({ table: world.table, resolve: () => [] }) }),
    subject: () => world.subject,
    after: (_ms, work) => {
      due = work;
      return () => void (due = undefined);
    },
    now: () => 0,
  });
  return {
    run,
    world,
    log,
    armed: () => !!due,
    /** Let the armed window end, and wait for what follows. */
    async elapse() {
      const work = due;
      due = undefined;
      work?.();
      await run.subjectChanged();
    },
  };
}

type Harness = ReturnType<typeof harness>;
const start = (h: Harness) => h.run.start();

const TRANSITIONS: {
  name: string;
  from?: (h: Harness) => unknown;
  on: (h: Harness) => unknown;
  to: Partial<LiveRunState>;
  open: number;
}[] = [
  { name: 'idle, start', on: start, to: { name: 'measuring' }, open: 1 },
  { name: 'idle, stop', on: (h) => h.run.stop(), to: { name: 'idle' }, open: 0 },
  {
    name: 'idle, start with no emulator',
    from: (h) => (h.world.subject = undefined),
    on: start,
    to: { name: 'failed', reason: 'Nothing runs on the target.' },
    open: 0,
  },
  {
    name: 'idle, start refused',
    from: (h) => (h.world.refuses = 'nothing is free'),
    on: start,
    to: { name: 'failed', reason: 'nothing is free' },
    open: 0,
  },
  {
    name: 'idle, start of a processor there is none of',
    on: (h) => h.run.start('peer'),
    to: { name: 'failed' },
    open: 0,
  },
  {
    name: 'failed, start',
    from: async (h) => ((h.world.refuses = 'x'), await start(h), (h.world.refuses = undefined)),
    on: start,
    to: { name: 'measuring' },
    open: 1,
  },
  {
    name: 'failed, stop',
    from: async (h) => ((h.world.refuses = 'x'), await start(h)),
    on: (h) => h.run.stop(),
    to: { name: 'idle' },
    open: 0,
  },
  { name: 'measuring, start', from: start, on: start, to: { name: 'measuring' }, open: 1 },
  { name: 'measuring, stop', from: start, on: (h) => h.run.stop(), to: { name: 'idle' }, open: 0 },
  { name: 'measuring, window', from: start, on: (h) => h.elapse(), to: { name: 'measuring' }, open: 1 },
  {
    name: 'measuring, the emulator stops',
    from: start,
    on: (h) => ((h.world.subject = undefined), h.run.subjectChanged()),
    to: { name: 'idle' },
    open: 0,
  },
  {
    name: 'measuring, the target changes',
    from: start,
    on: (h) => ((h.world.subject = 'device'), h.run.subjectChanged()),
    to: { name: 'idle' },
    open: 0,
  },
  {
    name: 'measuring, a reload found at the window',
    from: start,
    on: (h) => ((h.world.next = { lost: 'reloaded' }), h.elapse()),
    to: { name: 'idle', ended: 'The measurement ended: reloaded.' },
    open: 0,
  },
  {
    name: 'measuring, another start of the emulator found at the window',
    from: start,
    on: (h) => ((h.world.subject = 'emulator 2'), h.elapse()),
    to: { name: 'idle' },
    open: 0,
  },
  {
    name: 'measuring, a read fails',
    from: start,
    on: (h) => ((h.world.next = new Error('broken pipe')), h.elapse()),
    to: { name: 'failed', reason: 'broken pipe' },
    open: 0,
  },
];

test.each(TRANSITIONS)('$name', async ({ from, on, to, open }) => {
  const h = harness();
  await from?.(h);
  await on(h);
  expect(h.run.state()).toMatchObject(to);
  expect(h.world.open).toBe(open);
  expect(h.armed()).toBe(to.name === 'measuring');
});

describe('commands that overlap', () => {
  test('a second start while the first runs opens one session', async () => {
    const h = harness();
    await Promise.all([start(h), start(h)]);
    expect(h.log).toEqual(['open']);
  });

  test('a stop while starting closes what was opened', async () => {
    const h = harness();
    await Promise.all([start(h), h.run.stop()]);
    expect(h.log).toEqual(['open', 'close']);
    expect(h.run.state()).toEqual({ name: 'idle' });
    expect(h.armed()).toBe(false);
  });

  test('a start while stopping measures again', async () => {
    const h = harness();
    await start(h);
    await Promise.all([h.run.stop(), start(h)]);
    expect([h.run.state().name, h.world.open]).toEqual(['measuring', 1]);
  });
});

test('windows are numbered and published to subscribers until they leave', async () => {
  const h = harness();
  const seen: (number | undefined)[] = [];
  const leave = h.run.subscribe((s) => s.name === 'measuring' && seen.push(s.window?.number));
  await start(h);
  await h.elapse();
  await h.elapse();
  leave();
  await h.elapse();
  expect(seen).toEqual([undefined, 1, 2]);
});

test('the watched function is kept for the next measurement', async () => {
  const h = harness();
  await h.run.watch(0x100);
  await start(h);
  expect(h.run.state()).toMatchObject({ watching: 0x100 });
  await h.run.watch(undefined);
  expect(h.log).toEqual(['open', 'watch 256', 'watch undefined']);
});

test('cost is turned on and off within a measurement and does not outlive it', async () => {
  const h = harness();
  await start(h);
  await h.run.showCost({ interval: 1024, perSecond: 1000 });
  expect(h.run.state()).toMatchObject({ cost: { interval: 1024, perSecond: 1000 } });
  await h.run.showCost(undefined);
  await h.run.showCost({ interval: 64, perSecond: 1000 });
  await h.run.stop();
  await start(h);
  expect((h.run.state() as { cost?: unknown }).cost).toBeUndefined();
  expect(h.log).toEqual(['open', 'cost 1024', 'cost undefined', 'cost 64', 'close', 'open']);
});

test('a window says that modules changed, once', async () => {
  const h = harness();
  const changed: (boolean | undefined)[] = [];
  h.run.subscribe((s) => s.name === 'measuring' && s.window && changed.push(s.window.modulesChanged));
  await start(h);
  await h.elapse();
  h.world.table = 'b';
  await h.elapse();
  await h.elapse();
  expect(changed).toEqual([undefined, true, undefined]);
});
