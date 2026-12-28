import { describe, expect, test, TestRunner, type RunnerTestCase } from 'vitest';
import { META_DSP, META_FILE_DSP, noteDspUse, routeDspUse, withCall } from '../src/test-events/dsp-usage.ts';
import { buildRecord, planRecord, unattributedRecord, startRecord, taskOfEnv } from '../src/test-events/record.ts';
import TestEventsReporter from '../src/test-events/reporter.ts';
import { prune, pruneIfDue, type PruneFs } from '../src/test-events/prune.ts';
import { ProgressTracker } from '../src/test-events/progress.ts';
import { EventWriter, eventsFile, progressFile, safeStringify, type WriterFs } from '../src/test-events/writer.ts';

const facts = (meta: Record<string, unknown>) => ({
  file: 'a.test.ts',
  name: 'suite > case',
  start: 1000.4,
  durationMs: 250.6,
  state: 'passed',
  meta,
});

describe('record', () => {
  test('a test with DSP use and a declaration', () => {
    const rec = buildRecord(
      { run: 'r1', lane: 'lane-a', task: 'p:test-device--x--devx' },
      facts({
        declared: { device: 'devx', dsp: 'sharc', realDsp: true },
        dspUsage: { used: true, calls: ['pcm.tap'] },
      }),
    );
    expect(rec).toMatchObject({
      run: 'r1',
      lane: 'lane-a',
      task: 'p:test-device--x--devx',
      start: 1000,
      end: 1251,
      durationMs: 251,
      device: 'devx',
      dspMode: 'sharc',
      dsp: { used: true, calls: ['pcm.tap'] },
    });
  });

  test('no meta means no DSP use and no declaration', () => {
    const rec = buildRecord({ run: 'r', lane: 'l' }, facts({}));
    expect(rec.dsp).toEqual({ used: false, calls: [] });
    expect(rec).not.toHaveProperty('device');
    expect(rec).not.toHaveProperty('task');
  });

  test('plan and start records carry the task and the file', () => {
    const ctx = { run: 'r', lane: 'l', task: 'p:t' };
    expect(planRecord(ctx, 'a.ts', 4, 9)).toEqual({
      type: 'plan',
      run: 'r',
      lane: 'l',
      task: 'p:t',
      file: 'a.ts',
      total: 4,
      at: 9,
    });
    expect(startRecord(ctx, 'a.ts', 'n', 9)).toMatchObject({ type: 'start', name: 'n' });
  });

  test('the task comes from the Nx environment', () => {
    expect(taskOfEnv({ NX_TASK_TARGET_PROJECT: 'p', NX_TASK_TARGET_TARGET: 't' })).toBe('p:t');
    expect(taskOfEnv({ NX_TASK_TARGET_PROJECT: 'p' })).toBeUndefined();
  });
});

describe('writer', () => {
  const fakeFs = () => {
    const files = new Map<string, string>();
    const calls: string[] = [];
    const io: WriterFs = {
      append: (f, t) => {
        calls.push(`append ${f}`);
        files.set(f, (files.get(f) ?? '') + t);
      },
      mkdir: () => {},
      rename: (a, b) => {
        calls.push(`rename ${a}`);
        files.set(b, files.get(a) ?? '');
        files.delete(a);
      },
      size: (f) => files.get(f)?.length ?? 0,
      put: (f, t) => void files.set(f, t),
    };
    return { files, calls, io };
  };

  test('one append per record, one JSON line each', () => {
    const { files, calls, io } = fakeFs();
    const w = new EventWriter('/d/tests.jsonl', io);
    w.write({ a: 1 });
    w.write({ b: 2 });
    expect(calls).toEqual(['append /d/tests.jsonl', 'append /d/tests.jsonl']);
    expect(files.get('/d/tests.jsonl')).toBe('{"a":1}\n{"b":2}\n');
  });

  test('rotates to .1 past the size limit and keeps writing', () => {
    const { files, io } = fakeFs();
    const w = new EventWriter('/d/t.jsonl', io, 12);
    w.write({ n: 1 });
    w.write({ n: 2 });
    w.write({ n: 3 });
    expect(files.get('/d/t.jsonl.1')).toBe('{"n":2}\n');
    expect(files.get('/d/t.jsonl')).toBe('{"n":3}\n');
  });

  test('rotation counts bytes, not characters', () => {
    const { files, io } = fakeFs();
    const w = new EventWriter('/d/t.jsonl', io, 27);
    w.write({ s: 'ééé' }); // 12 characters, 15 bytes per line
    w.write({ s: 'ééé' });
    expect(files.get('/d/t.jsonl.1')).toBeDefined();
  });

  test('a failing write is dropped', () => {
    const { io } = fakeFs();
    const w = new EventWriter('/d/t.jsonl', {
      ...io,
      append: () => {
        throw new Error('disk full');
      },
    });
    expect(() => w.write({ a: 1 })).not.toThrow();
  });

  test('the run dir wins, else the worktree out dir by pid', () => {
    expect(eventsFile({ DIGI_RUN_DIR: '/r/x' }, '/wt', 7)).toBe('/r/x/tests-7.jsonl');
    expect(progressFile({ DIGI_RUN_DIR: '/r/x' }, 7)).toBe('/r/x/progress-7.json');
    expect(progressFile({}, 7)).toBeUndefined();
    expect(eventsFile({}, '/wt', 7)).toBe('/wt/out/test-events/7.jsonl');
  });
});

describe('DSP attribution', () => {
  test('distinct calls in first-use order', () => {
    const once = withCall(undefined, 'pcm.tap');
    expect(withCall(withCall(once, 'dsp.peek'), 'pcm.tap')).toEqual({ used: true, calls: ['pcm.tap', 'dsp.peek'] });
  });

  test('a call lands on the running test only', () => {
    const meta = TestRunner.getCurrentTest<RunnerTestCase>().meta as Record<string, unknown>;
    expect(meta[META_DSP]).toBeUndefined();
    noteDspUse('audio.capture');
    noteDspUse('reason: x');
    expect(meta[META_DSP]).toEqual({ used: true, calls: ['audio.capture', 'reason: x'] });
  });

  test('the next test starts clean', () => {
    const meta = TestRunner.getCurrentTest<RunnerTestCase>().meta as Record<string, unknown>;
    expect(meta[META_DSP]).toBeUndefined();
  });

  test('with no current test the use goes to the file', () => {
    const file: Record<string, unknown> = {};
    routeDspUse(undefined, file, 'load:m');
    routeDspUse(undefined, file, 'pcm.tap');
    expect(file[META_FILE_DSP]).toEqual({ used: true, calls: ['load:m', 'pcm.tap'] });
  });

  test('a concurrent test is not guessed: the use goes to the file', () => {
    const test = { meta: {} as Record<string, unknown>, concurrent: true };
    const file: Record<string, unknown> = {};
    routeDspUse(test, file, 'dsp.peek');
    expect(test.meta[META_DSP]).toBeUndefined();
    expect(file[META_FILE_DSP]).toMatchObject({ used: true });
  });

  test('an unattributed record names the file and the calls', () => {
    expect(unattributedRecord({ run: 'r', lane: 'l' }, 'a.ts', { used: true, calls: ['x'] }, 7)).toEqual({
      type: 'unattributed',
      run: 'r',
      lane: 'l',
      file: 'a.ts',
      at: 7,
      dsp: { used: true, calls: ['x'] },
    });
  });

  test('outside a test nothing throws', () => {
    expect(() => withCall(undefined, 'x')).not.toThrow();
  });
});

describe('declaration', () => {
  test('a root hook gives every test of the file the declared device and mode', async () => {
    const { noteDeclared } = await import('../src/test-events/dsp-usage.ts');
    noteDeclared({ device: 'devx', dsp: 'sharc', realDsp: true });
    const meta = TestRunner.getCurrentTest<RunnerTestCase>().meta as Record<string, unknown>;
    expect(meta.declared).toEqual({ device: 'devx', dsp: 'sharc', realDsp: true });
  });

  test('the next test has it without a call of its own', () => {
    const meta = TestRunner.getCurrentTest<RunnerTestCase>().meta as Record<string, unknown>;
    expect(meta.declared).toEqual({ device: 'devx', dsp: 'sharc', realDsp: true });
  });
});

describe('containment', () => {
  const fakeCase = (over: Record<string, unknown> = {}) =>
    ({
      type: 'test',
      fullName: 'a > b',
      module: { moduleId: '/wt/a.test.ts', meta: () => ({}) },
      meta: () => ({}),
      diagnostic: () => ({ startTime: 1, duration: 2 }),
      result: () => ({ state: 'passed' }),
      ...over,
    }) as never;

  test('metadata that cannot serialize is written safely', () => {
    const circular: Record<string, unknown> = { big: 10n };
    circular.self = circular;
    expect(JSON.parse(safeStringify(circular))).toEqual({ big: '10', self: '[Circular]' });
    const { io } = {
      io: { append: () => {}, mkdir: () => {}, rename: () => {}, size: () => 0, put: () => {} } as WriterFs,
    };
    expect(() => new EventWriter('/d/t.jsonl', io).write(circular)).not.toThrow();
  });

  test('a throwing sink warns once and disables the reporter', () => {
    const warnings: string[] = [];
    let writes = 0;
    const reporter = new TestEventsReporter({
      env: {},
      commit: () => 'abc',
      warn: (t) => warnings.push(t),
      sink: {
        write: () => {
          writes += 1;
          throw new Error('boom');
        },
      },
    });
    expect(() => reporter.onTestCaseReady(fakeCase())).not.toThrow();
    expect(() => reporter.onTestCaseResult(fakeCase())).not.toThrow();
    expect(writes).toBe(1);
    expect(warnings).toHaveLength(1);
  });

  test('a Vitest object that throws is contained in every hook', () => {
    const warnings: string[] = [];
    const reporter = new TestEventsReporter({
      env: {},
      commit: () => 'abc',
      warn: (t) => warnings.push(t),
      sink: { write: () => {} },
    });
    const bad = fakeCase({
      result: () => {
        throw new Error('no result');
      },
    });
    expect(() => reporter.onTestCaseResult(bad)).not.toThrow();
    expect(() => reporter.onTestModuleCollected({} as never)).not.toThrow();
    expect(() => reporter.onTestRunEnd([{} as never])).not.toThrow();
    expect(warnings).toHaveLength(1);
  });

  test('the tree mark is on every test record', () => {
    const records: object[] = [];
    const reporter = new TestEventsReporter({
      env: {},
      commit: () => 'abc',
      tree: () => 'dirty:1234',
      sink: { write: (r) => records.push(r) },
    });
    reporter.onTestCaseResult(fakeCase());
    expect(records[0]).toMatchObject({ commit: 'abc', tree: 'dirty:1234' });
  });

  test('a failing git lookup falls back to an unknown commit', () => {
    const records: object[] = [];
    const reporter = new TestEventsReporter({
      env: {},
      commit: () => {
        throw new Error('git hung');
      },
      sink: { write: (r) => records.push(r) },
    });
    reporter.onTestCaseResult(fakeCase());
    expect(records).toHaveLength(1);
    expect(records[0]).not.toHaveProperty('commit');
  });
});

describe('progress file', () => {
  test('counts plan, running and finished tests', () => {
    const t = new ProgressTracker('r', 'p:t');
    t.plan('a.ts', 3);
    t.plan('b.ts', 2);
    t.start('a.ts', 'one', 10);
    expect(t.snapshot(11)).toMatchObject({ n: 5, done: 0, open: { name: 'one' } });
    t.finish('a.ts', 'one', 20);
    t.start('a.ts', 'two', 21);
    expect(t.snapshot(22)).toMatchObject({ done: 1, open: { name: 'two' }, last: { name: 'one', end: 20 } });
  });

  test('the writer replaces the progress file in place', () => {
    const files = new Map<string, string>();
    const io: WriterFs = {
      append: () => {},
      mkdir: () => {},
      rename: () => {},
      size: () => 0,
      put: (f, t) => void files.set(f, t),
    };
    const w = new EventWriter('/d/tests-1.jsonl', io);
    w.putProgress('/d/progress-1.json', { done: 1 });
    w.putProgress('/d/progress-1.json', { done: 2 });
    expect(files.get('/d/progress-1.json')).toBe('{"done":2}');
  });
});

describe('pruning', () => {
  const DAY = 24 * 3600_000;
  const fake = (entries: Record<string, { size: number; ageMs: number }>, now: number, stamp?: number) => {
    const files = new Map(Object.entries(entries));
    let stampAt = stamp;
    const io: PruneFs = {
      list: (dir) => {
        const prefix = `${dir}/`;
        return [...files.keys()]
          .filter((f) => f.startsWith(prefix) && !f.slice(prefix.length).includes('/'))
          .map((f) => f.slice(prefix.length))
          .concat(
            dir.endsWith('runs/nx')
              ? [
                  ...new Set(
                    [...files.keys()]
                      .filter((f) => f.startsWith(`${dir}/`))
                      .map((f) => f.slice(dir.length + 1).split('/')[0]!),
                  ),
                ]
              : [],
          );
      },
      stat: (f) => (files.has(f) ? { size: files.get(f)!.size, mtimeMs: now - files.get(f)!.ageMs } : undefined),
      remove: (f) => void files.delete(f),
      stampTime: () => stampAt,
      touch: () => void (stampAt = now),
    };
    return { files, io };
  };
  const now = 100 * DAY;

  test('removes files older than seven days, keeps recent ones and the writer own file', () => {
    const { files, io } = fake(
      {
        '/o/test-events/1.jsonl': { size: 10, ageMs: 8 * DAY },
        '/o/test-events/2.jsonl': { size: 10, ageMs: DAY },
        '/o/test-events/3.jsonl': { size: 10, ageMs: 9 * DAY },
        '/o/runs/nx/s1/tests-5.jsonl': { size: 10, ageMs: 8 * DAY },
        '/o/runs/nx/s1/other.txt': { size: 10, ageMs: 30 * DAY },
      },
      now,
    );
    prune('/o', now, io, ['/o/test-events/3.jsonl']);
    expect([...files.keys()].toSorted()).toEqual([
      '/o/runs/nx/s1/other.txt',
      '/o/test-events/2.jsonl',
      '/o/test-events/3.jsonl',
    ]);
  });

  test('past the size cap the oldest go first', () => {
    const { files, io } = fake(
      {
        '/o/test-events/1.jsonl': { size: 60, ageMs: 3 * DAY },
        '/o/test-events/2.jsonl': { size: 60, ageMs: 2 * DAY },
        '/o/test-events/3.jsonl': { size: 60, ageMs: DAY },
      },
      now,
    );
    prune('/o', now, io, [], { capBytes: 100 });
    expect([...files.keys()]).toEqual(['/o/test-events/3.jsonl']);
  });

  test('runs at most every ten minutes', () => {
    const { io } = fake({}, now, now - 5 * 60_000);
    expect(pruneIfDue('/o', now, io)).toBe(false);
    const due = fake({}, now, now - 11 * 60_000);
    expect(pruneIfDue('/o', now, due.io)).toBe(true);
    expect(pruneIfDue('/o', now, due.io)).toBe(false);
  });

  test('a failing file system never throws', () => {
    const io = {
      ...fake({}, now).io,
      list: () => {
        throw new Error('io');
      },
    };
    expect(() => pruneIfDue('/o', now, io)).not.toThrow();
  });
});
