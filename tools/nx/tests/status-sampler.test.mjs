// The sampler pieces of the dashboard over fake samples: alert rules, lane CPU, task merge with slot waits, the sample
// store, the sampler window and the merge slot file. No process, database or socket is read.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { AlertState } from '../status/alerts.mjs';
import { laneCpu } from '../status/lanecpu.mjs';
import { readMergeSlot } from '../status/mergeslot.mjs';
import { Sampler, recentGate, thin } from '../status/sampler.mjs';
import { toSample } from '../status/sample.mjs';
import { SampleStore } from '../status/store.mjs';
import { completedTasks, kindOf, mergeTasks, runSpans, spansFromSamples } from '../status/tasks.mjs';

const A = '/lanes/alpha';
const B = '/lanes/beta';
const T0 = Date.parse('2026-12-01T10:00:00Z');

const sample = (at, over = {}) => ({
  at,
  cores: 16,
  idle: 8,
  busy: 50,
  emu: { budgeted: 0, actual: 0, budget: 12 },
  laneCpu: {},
  slots: [],
  waiting: [],
  runs: [],
  sessions: [],
  orphans: [],
  ...over,
});
const slot = (lane, target, ageS = 10, over = {}) => ({ lane, target, mode: 'zero', cores: 1, cpu: 90, ageS, ...over });
const waiter = (lane, target, waitedS, reason) => ({ lane, target, mode: 'zero', cores: 1, waitedS, reason });
const ids = (alerts) => alerts.map((a) => a.id);

describe('alert rules', () => {
  it('flags waiters while 4 or more cores are idle, not below', () => {
    const waiting = [waiter(A, 't:a', 5, 'idle 5.2 < 7')];
    expect(ids(new AlertState().observe(sample(T0, { waiting, idle: 4 })))).toEqual(['waiters-idle']);
    expect(ids(new AlertState().observe(sample(T0, { waiting, idle: 3.9 })))).toEqual([]);
    expect(ids(new AlertState().observe(sample(T0, { idle: 12 })))).toEqual([]);
  });

  it('flags a full budget used under 60 percent, not at 60 or without budget waiters', () => {
    const waiting = [waiter(A, 't:a', 5, 'cores 10 in use + 3 > budget 12')];
    const emu = (actual) => ({ budgeted: 10, actual, budget: 12 });
    expect(ids(new AlertState().observe(sample(T0, { waiting, emu: emu(7), idle: 0 })))).toEqual(['budget-underused']);
    expect(ids(new AlertState().observe(sample(T0, { waiting, emu: emu(7.2), idle: 0 })))).toEqual([]);
    const idleWait = [waiter(A, 't:a', 5, 'idle 1 < 7')];
    expect(ids(new AlertState().observe(sample(T0, { waiting: idleWait, emu: emu(1), idle: 0 })))).toEqual([]);
  });

  it('flags one task alone for over 3 minutes at the tail of a run, and resets when it is no longer alone', () => {
    const state = new AlertState();
    const tail = (at, extra = {}) =>
      sample(at, {
        runs: [{ lane: A, tasks: { ok: 4, fail: 0 } }],
        slots: [slot(A, 'p:test-device--x')],
        idle: 1,
        ...extra,
      });
    expect(ids(state.observe(tail(T0)))).toEqual([]);
    expect(ids(state.observe(tail(T0 + 179_000)))).toEqual([]);
    expect(ids(state.observe(tail(T0 + 181_000)))).toEqual(['tail-alone']);
    // a waiter in the lane means the run is not at its tail
    expect(ids(state.observe(tail(T0 + 200_000, { waiting: [waiter(A, 'p:t--y', 1)] })))).toEqual([]);
    expect(ids(state.observe(tail(T0 + 210_000)))).toEqual([]);
    // a run that has finished nothing is not at a tail
    const fresh = new AlertState();
    const first = sample(T0, { runs: [{ lane: A, tasks: { ok: 0, fail: 0 } }], slots: [slot(A, 'p:t')] });
    fresh.observe(first);
    expect(ids(fresh.observe({ ...first, at: T0 + 400_000 }))).toEqual([]);
  });

  it('flags the same target in two lanes and orphan emulators', () => {
    const alerts = new AlertState().observe(
      sample(T0, {
        slots: [slot(A, 'p:test-device--x'), slot(B, 'p:test-device--x'), slot(A, 'p:t--z')],
        orphans: [{ pid: 9, cpu: 55 }],
      }),
    );
    expect(ids(alerts)).toEqual(['duplicate-target', 'orphan-emulator']);
    expect(alerts[0].text).toContain('alpha and beta');
  });
});

describe('slot holder alerts', () => {
  const held = (over) => slot(A, 'g:test-device--x', 100, { pid: 7, ...over });
  it('flags a holder using 1.5 times its budget or more', () => {
    const state = new AlertState();
    expect(ids(state.observe(sample(T0, { slots: [held({ cores: 1, cpu: 149 })] })))).toEqual([]);
    const [alert] = state.observe(sample(T0, { slots: [held({ cores: 1, cpu: 400 })] }));
    expect(alert).toMatchObject({ id: 'slot-overuse', text: 'g:test-device--x uses 4.0 cores on a 1-core budget' });
  });

  it('flags a holder idle for over 60 s while a build runs below it, and forgets it when the build ends', () => {
    const state = new AlertState();
    const building = (at, cpu = 82) =>
      sample(at, { slots: [held({ cores: 3, cpu, kinds: { cargo: { cpu: 80, n: 1 } } })] });
    expect(ids(state.observe(building(T0)))).toEqual([]);
    expect(ids(state.observe(building(T0 + 59_000)))).toEqual([]);
    expect(ids(state.observe(building(T0 + 61_000)))).toEqual(['slot-held-during-build']);
    // the holder works itself: not idle
    expect(ids(state.observe(building(T0 + 70_000, 180)))).toEqual([]);
    // the build ended: the timer restarts
    expect(ids(state.observe(sample(T0 + 80_000, { slots: [held({ cpu: 1 })] })))).toEqual([]);
    expect(ids(state.observe(building(T0 + 130_000)))).toEqual([]);
  });
});

describe('lane cpu', () => {
  it('attributes by command, by the nearest rooted ancestor, and the rest to the empty lane', () => {
    const p = (pid, ppid, cpu, command) => ({ pid, ppid, cpu, command });
    const procs = [
      p(1, 0, 10, 'launchd'),
      p(10, 1, 0, `node ${A}/tools/nx/nx.mjs`),
      p(11, 10, 200, 'cargo build'), // below a run root of alpha
      p(20, 1, 0, 'claude'), // session root of beta
      p(21, 20, 100, 'node whatever'),
      p(30, 1, 50, 'chrome'),
      p(31, 1, 40, 'self'),
    ];
    const out = laneCpu({
      procs,
      worktrees: [A, B],
      roots: [
        { pid: 10, lane: A },
        { pid: 20, lane: B },
      ],
      exclude: [31],
    });
    expect(out[A]).toBeCloseTo(2);
    expect(out[B]).toBeCloseTo(1);
    expect(out['']).toBeCloseTo(0.6);
  });
});

describe('tasks', () => {
  it('classifies targets into the timeline kinds', () => {
    expect(kindOf('core/fx:test-device--a', 'sharc')).toBe('coupled');
    expect(kindOf('core/fx:test-device--a', 'zero')).toBe('device');
    expect(kindOf('x:rust-tests')).toBe('rust');
    expect(kindOf('x:python-tests')).toBe('python');
    expect(kindOf('x:test-host')).toBe('ts');
    expect(kindOf('x:lint')).toBe('lint');
    expect(kindOf('@digi/web:check')).toBe('lint');
    expect(kindOf('x:build:ui')).toBe('build');
  });

  it('derives slot waits and runs from samples, and keeps open ones open', () => {
    const samples = [
      sample(T0, { waiting: [waiter(A, 'p:test-device--x', 20)] }),
      sample(T0 + 2000, { waiting: [waiter(A, 'p:test-device--x', 22)] }),
      sample(T0 + 4000, { slots: [slot(A, 'p:test-device--x', 1)] }),
      sample(T0 + 6000, { slots: [slot(A, 'p:test-device--x', 3)], waiting: [waiter(B, 'p:t--y', 2)] }),
      sample(T0 + 8000, { slots: [slot(A, 'p:test-device--x', 5)], waiting: [waiter(B, 'p:t--y', 4)] }),
    ];
    const spans = spansFromSamples(samples);
    expect(spans.waits).toEqual([
      { lane: A, target: 'p:test-device--x', from: T0 - 20_000, to: T0 + 3000 },
      { lane: B, target: 'p:t--y', from: T0 + 4000 },
    ]);
    expect(spans.runs).toMatchObject([{ lane: A, target: 'p:test-device--x', start: T0 + 3000 }]);
    expect(spans.runs[0].end).toBeUndefined();
  });

  it('merges history with the wait before it and adds spans the history has not recorded', () => {
    const spans = {
      modes: { 'p:test-device--x': 'sharc' },
      waits: [{ lane: A, target: 'p:test-device--x', from: T0 - 20_000, to: T0 }],
      runs: [
        { lane: A, target: 'p:test-device--x', start: T0, end: T0 + 60_000, mode: 'sharc' },
        { lane: B, target: 'q:test-device--new', start: T0 + 5000, mode: 'zero' }, // running, no history yet
      ],
    };
    const completed = completedTasks(
      [
        {
          lane: A,
          runs: [
            { id: 'p:test-device--x', code: 0, start: T0 - 21_000, ms: 82_000 },
            { id: 'p:t--bad', code: 1, start: T0, ms: 1000 },
            { id: 'old:t', code: 0, start: T0 - 9_000_000, ms: 1000 },
          ],
        },
      ],
      T0 - 3_600_000,
      spans.modes,
    );
    const tasks = mergeTasks({ completed, spans, now: T0 + 30_000 });
    expect(tasks.map((t) => [t.id, t.state, t.kind, t.waitMs ?? 0])).toEqual([
      ['p:test-device--x', 'done', 'coupled', 20_000],
      ['p:t--bad', 'failed', 'other', 0],
      ['q:test-device--new', 'running', 'device', 0],
    ]);
  });

  it('spans a run from its process age, so a run that began before the server started has its bar', () => {
    const run = (pid, ageS, ok) => ({ pid, lane: A, command: 'nx.mjs run x', ageS, tasks: { ok, fail: 0 } });
    const spans = runSpans([
      sample(T0, { runs: [run(1, 600, 2), run(2, 30, 0)] }),
      sample(T0 + 2000, { runs: [run(1, 602, 3)] }),
    ]);
    expect(spans.find((r) => r.pid === 1)).toMatchObject({ start: T0 - 600_000, tasks: { ok: 3 } });
    expect(spans.find((r) => r.pid === 1).end).toBeUndefined();
    expect(spans.find((r) => r.pid === 2)).toMatchObject({ start: T0 - 30_000, end: T0 });
  });

  it('shows a task still waiting as a waiting bar', () => {
    const spans = { modes: {}, waits: [{ lane: A, target: 'p:test-device--x', from: T0 }], runs: [] };
    expect(mergeTasks({ completed: [], spans, now: T0 + 9000 })).toMatchObject([
      { id: 'p:test-device--x', state: 'waiting', waitMs: 9000 },
    ]);
  });
});

describe('sample store', () => {
  const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'status-store-'));
  it('appends, reloads the samples of the window, skips a torn line and rotates at the limit', () => {
    const dir = tmp();
    const store = new SampleStore(dir, 400);
    for (let i = 0; i < 12; i++) store.append({ at: T0 + i * 1000, pad: 'x'.repeat(40) });
    expect(fs.existsSync(path.join(dir, 'samples.jsonl.1'))).toBe(true);
    fs.appendFileSync(path.join(dir, 'samples.jsonl'), '{"at": 99999999999999, "tor');
    const loaded = store.load(T0 + 6000).map((s) => s.at);
    expect(loaded[0]).toBeGreaterThanOrEqual(T0 + 6000);
    expect(loaded.at(-1)).toBe(T0 + 11_000);
    expect(loaded).toEqual([...loaded].toSorted((a, b) => a - b));
    fs.rmSync(dir, { recursive: true });
  });
});

describe('sampler', () => {
  const snapshot = (at, lane = A) => ({
    at,
    machine: {
      cores: { total: 16 },
      busy: { overall: 25 },
      load: 2,
      reserve: 4,
      emulatorCores: { used: 1, budget: 12 },
    },
    laneCpu: { [lane]: 1.5 },
    emulators: [{ slot: 'slot-0', pid: 5, lane, target: 'p:test-device--x', mode: 'zero', cores: 1, cpu: 80, ageS: 5 }],
    waiting: [],
    runs: [],
    sessions: [{ pid: 7, lane, ageS: 100 }],
    leftovers: { runaway: [] },
    why: 'tail: p:test-device--x',
  });

  it('keeps one hour, reads the heavy sources every 10 s, and builds the history', async () => {
    let now = T0;
    let heavy = 0;
    let lanesRead = 0;
    const stored = [];
    const sampler = new Sampler({
      now: () => now,
      store: { append: (s) => stored.push(s), load: () => [] },
      readLanes: () => {
        lanesRead++;
        return [{ lane: A, runs: [{ id: 'p:t--done', code: 0, start: T0 - 60_000, ms: 30_000 }] }];
      },
      collect: async (isHeavy) => {
        if (isHeavy) heavy++;
        return { snapshot: snapshot(now), mergeSlot: { state: 'unknown' }, worktrees: [A] };
      },
    });
    const seen = [];
    sampler.subscribe((s) => seen.push(s.at));
    for (let i = 0; i < 5; i++) {
      await sampler.tick();
      now += 2000;
    }
    expect([heavy, lanesRead]).toEqual([1, 1]);
    now = T0 + 10_000;
    await sampler.tick();
    expect(heavy).toBe(2);
    expect(seen).toHaveLength(6);
    expect(stored).toHaveLength(6);
    const h = sampler.history(30);
    expect(h.samples).toHaveLength(6);
    expect(h.tasks.map((t) => t.id).toSorted()).toEqual(['p:t--done', 'p:test-device--x']);
    expect(h.lanes).toEqual([{ lane: A, name: 'alpha', sessions: [{ pid: 7, ageS: 100 }] }]);
    now = T0 + 61 * 60_000;
    await sampler.tick();
    expect(sampler.history(60).samples).toHaveLength(1);
    expect(sampler.latest().laneCpu).toEqual({ [A]: 1.5 });
  });

  it('restores stored samples and keeps the alert timers running', () => {
    const old = [sample(T0 - 5000), sample(T0 - 3000)];
    const sampler = new Sampler({ now: () => T0, store: { load: () => old, append() {} }, collect: async () => ({}) });
    sampler.restore();
    expect(sampler.history(5).samples.map((s) => s.at)).toEqual([T0 - 5000, T0 - 3000]);
  });

  it('turns a snapshot into a compact sample with actual emulator cores', () => {
    const s = toSample(snapshot(T0));
    expect(s.emu).toEqual({ budgeted: 1, actual: 0.8, budget: 12 });
    expect(s.idle).toBe(12);
  });

  it('summarises recent multi-task run clusters as gate runs', () => {
    const run = (id, start, ms, code = 0) => ({ id, code, start, ms });
    const out = recentGate([
      {
        lane: A,
        runs: [run('a', T0, 10_000), run('b', T0 + 1000, 30_000, 1), run('lone', T0 + 3_000_000, 1000)],
      },
    ]);
    expect(out).toHaveLength(1);
    expect(out[0]).toMatchObject({ lane: A, tasks: 2, failed: 1, wall: 31_000 });
    expect(out[0].parallelism).toBeCloseTo(40 / 31);
  });
});

describe('merge slot', () => {
  const io = (text) => ({ read: () => text });
  it('reads the file if present and says unknown when absent or unreadable', () => {
    expect(readMergeSlot({ io: io(undefined), commonDir: '/c' })).toEqual({ state: 'unknown' });
    expect(readMergeSlot({ io: io('{'), commonDir: '/c' })).toEqual({ state: 'unknown' });
    expect(readMergeSlot({ io: io(undefined), commonDir: undefined })).toEqual({ state: 'unknown' });
    expect(
      readMergeSlot({
        io: io('{"holder":"lane-1","pr":910,"since":"2026-12-01T09:39:58Z","queue":["a","b"]}'),
        commonDir: '/c',
      }),
    ).toEqual({
      state: 'held',
      holder: 'lane-1',
      pr: 910,
      branch: undefined,
      since: Date.parse('2026-12-01T09:39:58Z'),
      queue: [{ by: 'a' }, { by: 'b' }],
    });
    expect(readMergeSlot({ io: io('{"holder":null,"queue":[]}'), commonDir: '/c' }).state).toBe('free');
  });
});

describe('history thinning', () => {
  it('keeps short windows whole and thins long ones evenly, newest sample kept', () => {
    const list = Array.from({ length: 10 }, (_, i) => ({ at: i }));
    expect(thin(list, 10)).toBe(list);
    expect(thin(list, 4).map((s) => s.at)).toEqual([0, 3, 6, 9]);
  });
});
