// The per-test history views over fake records.
import { describe, expect, it } from 'vitest';
import {
  emuCostByModule,
  emuCostRanking,
  flakyTests,
  hookDspFiles,
  parseTestRecords,
  readTestFiles,
  slowestTests,
  unusedDsp,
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

describe('emulator cost', () => {
  const emu = (audioS, dspInsns, core = 'core-a') => ({ audioS, dspInsns, core });

  it('ranks by total instructions and leaves out tests with too little audio', () => {
    const records = [
      rec({ name: 'big', emu: emu(4, 8e9) }),
      rec({ name: 'dense', emu: emu(1, 5e9) }),
      rec({ name: 'short', emu: emu(0.2, 9e9) }),
      rec({ name: 'none' }),
    ];
    const rows = emuCostRanking(records);
    expect(rows.map((r) => r.name)).toEqual(['big', 'dense']);
    expect(rows[0].rate).toBe(2e9);
  });

  it('keeps two cores of one test apart', () => {
    const rows = emuCostRanking([rec({ emu: emu(2, 2e9) }), rec({ emu: emu(2, 6e9, 'core-b'), run: 'r2' })]);
    expect(rows.map((r) => r.core).sort()).toEqual(['core-a', 'core-b']);
  });

  it('sums the tests that loaded a module', () => {
    const calls = ['pcm.tap', 'load:acme/saw'];
    const rows = emuCostByModule([
      rec({ name: 'a', emu: emu(2, 2e9), dsp: { used: true, calls } }),
      rec({ name: 'b', emu: emu(2, 4e9), dsp: { used: true, calls } }),
    ]);
    expect(rows).toEqual([{ module: 'acme/saw', core: 'core-a', tests: 2, insns: 6e9, audioS: 4, rate: 1.5e9 }]);
  });
});
