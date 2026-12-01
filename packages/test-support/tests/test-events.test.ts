import { describe, expect, test, TestRunner, type RunnerTestCase } from 'vitest';
import { META_DSP, META_FILE_DSP, noteDspUse, routeDspUse, withCall } from '../src/test-events/dsp-usage.ts';
import { buildRecord, planRecord, unattributedRecord, startRecord, taskOfEnv } from '../src/test-events/record.ts';
import { EventWriter, eventsFile, type WriterFs } from '../src/test-events/writer.ts';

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
      facts({ declared: { device: 'devx', dsp: 'sharc' }, dspUsage: { used: true, calls: ['pcm.tap'] } }),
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
    expect(eventsFile({ DIGI_RUN_DIR: '/r/x' }, '/wt', 7)).toBe('/r/x/tests.jsonl');
    expect(eventsFile({}, '/wt', 7)).toBe('/wt/out/test-events/7.jsonl');
  });
});

describe('DSP attribution', () => {
  test('distinct calls in first-use order', () => {
    const once = withCall(undefined, 'pcm.tap');
    expect(withCall(withCall(once, 'dsp.peek'), 'pcm.tap')).toEqual({ used: true, calls: ['pcm.tap', 'dsp.peek'] });
  });

  test('a call lands on the running test only', () => {
    const meta = TestRunner.getCurrentTest<RunnerTestCase>()!.meta as Record<string, unknown>;
    expect(meta[META_DSP]).toBeUndefined();
    noteDspUse('audio.capture');
    noteDspUse('load:mod');
    expect(meta[META_DSP]).toEqual({ used: true, calls: ['audio.capture', 'load:mod'] });
  });

  test('the next test starts clean', () => {
    const meta = TestRunner.getCurrentTest<RunnerTestCase>()!.meta as Record<string, unknown>;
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
    noteDeclared({ device: 'devx', dsp: 'sharc' });
    const meta = TestRunner.getCurrentTest<RunnerTestCase>()!.meta as Record<string, unknown>;
    expect(meta.declared).toEqual({ device: 'devx', dsp: 'sharc' });
  });

  test('the next test has it without a call of its own', () => {
    const meta = TestRunner.getCurrentTest<RunnerTestCase>()!.meta as Record<string, unknown>;
    expect(meta.declared).toEqual({ device: 'devx', dsp: 'sharc' });
  });
});
