// The per-test history views over fake records.
import { describe, expect, it } from 'vitest';
import {
  flakyTests,
  hookDspFiles,
  parseTestRecords,
  readTestFiles,
  slowestTests,
  unusedDsp,
  unusedDspLines,
} from '../gate-history/tests.mjs';

let clock = 0;
const rec = (over) => ({
  type: 'test',
  run: 'r1',
  file: 'a.ts',
  name: 't',
  commit: 'c1',
  tree: 'clean',
  state: 'passed',
  durationMs: 100,
  start: (clock += 10),
  end: clock + 5,
  dsp: { used: false, calls: [] },
  ...over,
});

describe('slowest tests', () => {
  it('ranks by the median over runs, so one slow run does not decide', () => {
    const records = [
      ...[100, 100, 9000].map((d, i) => rec({ name: 'steady', run: `r${i}`, durationMs: d })),
      ...[500, 600, 700].map((d, i) => rec({ name: 'slow', run: `r${i}`, durationMs: d })),
    ];
    expect(slowestTests(records, 5).map((t) => [t.name, t.medianMs, t.runs])).toEqual([
      ['slow', 600, 3],
      ['steady', 100, 3],
    ]);
  });

  it('skips tests that did not run', () => {
    expect(slowestTests([rec({ state: 'skipped', durationMs: 5000 })])).toEqual([]);
  });
});

describe('flaky tests', () => {
  it('needs a pass and a fail on the same commit', () => {
    const records = [
      rec({ run: 'r1' }),
      rec({ run: 'r2', state: 'failed' }),
      rec({ name: 'other', run: 'r1' }),
      rec({ name: 'other', run: 'r2', state: 'failed', commit: 'c2' }),
    ];
    expect(flakyTests(records)).toEqual([
      { file: 'a.ts', name: 't', commit: 'c1', tree: 'clean', passed: 1, failed: 1 },
    ]);
  });

  it('a dirty tree that changed between the runs is not flaky; the same dirty tree is', () => {
    const edited = [rec({ tree: 'dirty:aa' }), rec({ run: 'r2', state: 'failed', tree: 'dirty:bb' })];
    expect(flakyTests(edited)).toEqual([]);
    const same = [rec({ tree: 'dirty:aa' }), rec({ run: 'r2', state: 'failed', tree: 'dirty:aa' })];
    expect(flakyTests(same)).toHaveLength(1);
    expect(flakyTests([rec({ tree: undefined }), rec({ tree: undefined, state: 'failed' })])).toEqual([]);
  });

  it('a record without a commit is never compared', () => {
    expect(flakyTests([rec({ commit: undefined }), rec({ commit: undefined, state: 'failed' })])).toEqual([]);
  });
});

describe('declared sharc without DSP use', () => {
  const run = (id, file, used, dspMode = 'sharc') => [
    rec({ run: id, file, dspMode, dsp: { used, calls: used ? ['pcm.tap'] : [] } }),
  ];
  it('lists a file with no use in its last N runs only', () => {
    const records = [
      ...['r1', 'r2', 'r3'].flatMap((id) => run(id, 'idle.ts', false)),
      ...['r1', 'r2', 'r3'].flatMap((id) => run(id, 'busy.ts', id === 'r3')),
      ...['r1', 'r2', 'r3'].flatMap((id) => run(id, 'zero.ts', false, 'zero')),
      ...['r1', 'r2'].flatMap((id) => run(id, 'young.ts', false)),
    ];
    expect(unusedDsp(records, 3).map((f) => f.file)).toEqual(['idle.ts']);
  });

  it('DSP use outside any test (hooks) keeps the file out of the candidates and lists it separately', () => {
    const hook = { type: 'unattributed', run: 'r2', file: 'hook.ts', at: 5, dsp: { used: true, calls: ['load:m'] } };
    const records = [...['r1', 'r2', 'r3'].flatMap((id) => run(id, 'hook.ts', false)), hook];
    expect(unusedDsp(records, 3)).toEqual([]);
    expect(hookDspFiles(records, 3)).toEqual([{ file: 'hook.ts', runs: 1, calls: ['load:m'] }]);
  });

  it('a file that declared sharc only in older runs is not listed', () => {
    const records = [
      ...run('r0', 'moved.ts', false),
      ...['r1', 'r2', 'r3'].flatMap((id) => run(id, 'moved.ts', false, 'link')),
    ];
    expect(unusedDsp(records, 3)).toEqual([]);
  });

  it('judges only passed records: failures alone list nothing, a failed record does not count as no use', () => {
    const failed = (id, file) => rec({ run: id, file, state: 'failed', dspMode: 'sharc' });
    const records = [
      ...['r1', 'r2', 'r3'].map((id) => failed(id, 'broken.ts')),
      ...['r1', 'r2', 'r3'].flatMap((id) => [...run(id, 'mixed.ts', id === 'r3'), failed(id, 'mixed.ts')]),
      ...['r1', 'r2', 'r3'].flatMap((id) => [...run(id, 'idle.ts', false), failed(id, 'idle.ts')]),
    ];
    expect(unusedDsp(records, 3)).toEqual([{ file: 'idle.ts', runs: 3, tests: 3 }]);
  });

  it('a file with mixed modes in the last runs is not listed', () => {
    const records = [...run('r1', 'm.ts', false, 'link'), ...run('r2', 'm.ts', false), ...run('r3', 'm.ts', false)];
    expect(unusedDsp(records, 3)).toEqual([]);
  });

  it('the gate names a file of its run without a use, and not one whose DSP test may be the failed one', () => {
    const records = [
      ...run('r1', 'idle.ts', false),
      ...run('r1', 'busy.ts', true),
      ...run('r1', 'red.ts', false),
      rec({ run: 'r1', file: 'red.ts', state: 'failed', dspMode: 'sharc' }),
    ];
    expect(unusedDspLines(records)).toEqual([expect.stringContaining('idle.ts')]);
  });

  it('an old use outside the last runs does not count', () => {
    const records = [...run('r0', 'f.ts', true), ...['r1', 'r2', 'r3'].flatMap((id) => run(id, 'f.ts', false))];
    expect(unusedDsp(records, 3).map((f) => f.file)).toEqual(['f.ts']);
  });
});

describe('reading records', () => {
  it('keeps unattributed records and honours the window by their time', () => {
    const line = JSON.stringify({ type: 'unattributed', run: 'r', file: 'f', at: 100, dsp: { used: true, calls: [] } });
    const fs = {
      realpathSync: () => '/o',
      readdirSync: (d) => (d.endsWith('runs/nx') ? ['s'] : d.endsWith('/s') ? ['tests.jsonl'] : []),
      readFileSync: () => line,
    };
    expect(readTestFiles(['/w'], 50, fs)).toHaveLength(1);
    expect(readTestFiles(['/w'], 500, fs)).toEqual([]);
  });

  it('keeps test records, drops plan, start and torn lines', () => {
    const text = [JSON.stringify({ type: 'plan' }), JSON.stringify(rec({})), '{torn'].join('\n');
    expect(parseTestRecords([text])).toHaveLength(1);
  });

  it('reads a shared out directory once and honours the window', () => {
    const line = JSON.stringify(rec({ end: 1000 }));
    const reads = [];
    const fs = {
      realpathSync: () => '/main/out',
      readdirSync: (d) =>
        d.endsWith('runs/nx') ? ['s1', 's1.log'] : d.endsWith('/s1') ? ['tests-7.jsonl', 'progress-7.json'] : [],
      readFileSync: (f) => (reads.push(f), line),
    };
    expect(readTestFiles(['/wt/a', '/wt/b'], 0, fs)).toHaveLength(1);
    expect(reads).toEqual(['/main/out/runs/nx/s1/tests-7.jsonl']);
    expect(readTestFiles(['/wt/a'], 5000, fs)).toEqual([]);
  });
});
