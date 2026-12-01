// Live task bars and test progress over fake process tables, samples and records.
import { describe, expect, it } from 'vitest';
import { attribute } from '../status/lanecpu.mjs';
import { liveTasks } from '../status/livetasks.mjs';
import { parsePs, parsePsEnv } from '../status/processes.mjs';
import { progressLabel } from '../status/web/layout.js';
import { parseRecords, progressOf, readProgress, readSegments, stampMs } from '../status/testprogress.mjs';
import { mergeTasks, spansFromSamples } from '../status/tasks.mjs';

const A = '/lanes/alpha';
const T0 = Date.parse('2026-12-02T10:00:00Z');

const PS = `  10     1   0.0  1000 05:00 node /lanes/alpha/tools/nx/nx.mjs run-many
  11    10  90.0  2000 04:10 /bin/sh -c vitest run
  12    11  80.0  2000 04:05 node vitest worker
  13     1  70.0  2000 09:00 digi-emud --orphan
  14    10  10.0  2000 00:20 node other`;
const ENVPS = `  10 ttys001 node /lanes/alpha/tools/nx/nx.mjs run-many HOME=/x
  11 ?? /bin/sh -c vitest run NX_TASK_TARGET_PROJECT=core/fx NX_TASK_TARGET_TARGET=test-device--devx SECRET=nope
  12 ?? node vitest worker NX_TASK_TARGET_PROJECT=core/fx NX_TASK_TARGET_TARGET=test-device--devx
  13 ?? digi-emud --orphan NX_TASK_TARGET_PROJECT=core/old NX_TASK_TARGET_TARGET=test-device--devx
  14 ?? node other NX_TASK_TARGET_PROJECT=core/lint NX_TASK_TARGET_TARGET=lint`;

describe('live tasks from the process table', () => {
  const procs = parsePs(PS);
  const extra = parsePsEnv(ENVPS);
  const lanes = attribute({ procs, worktrees: [A], roots: [{ pid: 10, lane: A }] });

  it('groups processes by lane and task, the oldest one gives the start', () => {
    expect(liveTasks({ procs, extra, lanes })).toEqual([
      { lane: A, id: 'core/fx:test-device--devx', ageS: 250, pids: 2 },
      { lane: A, id: 'core/lint:lint', ageS: 20, pids: 1 },
    ]);
  });

  it('ignores an orphan reparented to init and the env of other variables', () => {
    expect(liveTasks({ procs, extra, lanes }).some((t) => t.id.startsWith('core/old'))).toBe(false);
    expect(JSON.stringify(extra)).not.toContain('nope');
  });
});

const sample = (at, live) => ({ at, waiting: [], slots: [], runs: [], live });
const live = (id, ageS, progress) => ({ lane: A, id, ageS, progress });

describe('live bars in the timeline', () => {
  it('a running task with no slot gets a bar; it closes when the process ends', () => {
    const samples = [sample(T0, [live('p:lint', 5)]), sample(T0 + 2000, [live('p:lint', 7)]), sample(T0 + 4000, [])];
    const spans = spansFromSamples(samples);
    const tasks = mergeTasks({ completed: [], spans, now: T0 + 4000 });
    expect(tasks).toMatchObject([{ id: 'p:lint', source: 'live', state: 'done', start: T0 - 5000, end: T0 + 2000 }]);
  });

  it('a still running task is running; history replaces it when the run ends', () => {
    const spans = spansFromSamples([sample(T0, [live('p:lint', 5)])]);
    expect(mergeTasks({ completed: [], spans, now: T0 })[0]).toMatchObject({ state: 'running', end: undefined });
    const completed = [
      { lane: A, id: 'p:lint', kind: 'lint', start: T0 - 5000, end: T0 + 1000, state: 'done', source: 'history' },
    ];
    const merged = mergeTasks({ completed, spans: spansFromSamples([sample(T0, [])]), now: T0 + 5000 });
    expect(merged.filter((t) => t.id === 'p:lint')).toHaveLength(1);
    expect(merged[0].source).toBe('history');
  });

  it('progress goes on the slot bar of the same task', () => {
    const progress = { k: 3, n: 9, name: 't', since: T0 };
    const samples = [
      {
        ...sample(T0, [live('p:test-device--devx', 30, progress)]),
        slots: [{ lane: A, target: 'p:test-device--devx', mode: 'zero', ageS: 30 }],
      },
    ];
    const tasks = mergeTasks({ completed: [], spans: spansFromSamples(samples), now: T0 });
    expect(tasks).toHaveLength(1);
    expect(tasks[0]).toMatchObject({ source: 'slot', progress });
  });

  it('a task waiting for a slot shows as waiting, not twice', () => {
    const s = {
      ...sample(T0, [live('p:test-device--devx', 30)]),
      waiting: [{ lane: A, target: 'p:test-device--devx', mode: 'zero', waitedS: 20 }],
    };
    const tasks = mergeTasks({ completed: [], spans: spansFromSamples([s]), now: T0 });
    expect(tasks.map((t) => t.state)).toEqual(['waiting']);
  });
});

const rec = (over) => JSON.stringify({ run: 'r1', lane: A, task: 'p:t', file: 'a.ts', ...over });

describe('test progress', () => {
  const text = [
    rec({ type: 'plan', total: 2 }),
    rec({ type: 'plan', file: 'b.ts', total: 3 }),
    rec({ type: 'start', name: 'one', at: 100 }),
    rec({ type: 'test', name: 'one', start: 100, end: 150, state: 'passed', dsp: { used: false, calls: [] } }),
    rec({ type: 'start', name: 'two', at: 150 }),
  ].join('\n');

  it('k of n with the running test', () => {
    expect(progressOf(parseRecords(text), 'p:t')).toMatchObject({ k: 2, n: 5, name: 'two', since: 150 });
  });

  it('with nothing running it names the last finished test', () => {
    const done = [text, rec({ type: 'test', name: 'two', start: 150, end: 200, state: 'passed' })].join('\n');
    expect(progressOf(parseRecords(done), 'p:t')).toMatchObject({ k: 2, n: 5, name: 'two', since: 200 });
  });

  it('only the newest run counts, only the task asked', () => {
    const more = [
      rec({ run: 'r0', type: 'plan', total: 50 }),
      text,
      rec({ task: 'p:other', type: 'plan', total: 1, run: 'r2' }),
    ].join('\n');
    expect(progressOf(parseRecords(more), 'p:t').n).toBe(5);
    expect(progressOf(parseRecords(more), 'p:none')).toBeUndefined();
  });

  it('a cut first line and garbage are skipped', () => {
    expect(parseRecords(`xx"}\n${rec({ type: 'plan', total: 1 })}\n{broken`)).toHaveLength(1);
  });

  it('reads the newest run dirs of a lane through io', () => {
    const files = { [`${A}/out/runs/nx/2026-12-02T10-00-00-000Z-5/tests.jsonl`]: text };
    const io = {
      readdir: () => ['2026-12-02T10-00-00-000Z-5', '2026-12-02T10-00-00-000Z-5.log'],
      read: (f) => files[f],
    };
    expect(readProgress({ io, lane: A, task: 'p:t' })).toMatchObject({ k: 2, n: 5 });
  });

  it('segments of a finished task within its window', () => {
    const file = [
      rec({ type: 'test', name: 'x', start: 100, end: 200, state: 'passed' }),
      rec({ type: 'test', name: 'y', start: 9000, end: 9100, state: 'failed' }),
    ].join('\n');
    const dir = '2026-12-02T10-00-00-000Z-5';
    const io = { readdir: () => [dir], read: () => file };
    const to = stampMs(dir) + 1;
    expect(readSegments({ io, lane: A, task: 'p:t', from: 0, to: to + 1e9 }).map((s) => s.name)).toEqual(['x', 'y']);
    expect(readSegments({ io, lane: A, task: 'p:t', from: 0, to: 150 })).toEqual([]);
  });

  it('labels the running test', () => {
    expect(progressLabel({ k: 2, n: 5, name: 'two', since: 150 }, 12_150)).toBe('test 2 of 5: two, 12s');
    expect(progressLabel(undefined, 0)).toBeUndefined();
  });
});
