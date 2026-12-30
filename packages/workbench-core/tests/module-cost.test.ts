import assert from 'node:assert/strict';
import { test } from 'vitest';
import type { CalProfileDoc } from '../src/profile/calibration-view.ts';
import { moduleCredit, moduleRows, perSamplePerVoice, tierSplit, type PcReport } from '../src/profile/module-cost.ts';

const report: PcReport = {
  blocks: 4,
  series: [
    {
      cpu: 'sharc',
      series: 'pc',
      owners: [
        { owner: 'runtime', self_count: 400 },
        { owner: 'acme/voice', self_count: 200 },
        { owner: 'acme/other', self_count: 40 },
      ],
      functions: [
        { name: '_pk_coef', module: 'acme/voice', self_count: 40 },
        { name: '_pk_run', module: 'acme/voice', self_count: 120 },
        { name: '_other', module: 'acme/other', self_count: 40 },
        { name: '_dv_scan', self_count: 300 },
      ],
      loops: [
        {
          module: 'acme/voice',
          function: '_pk_render',
          depth: 0,
          start: 16,
          end: 48,
          count: 'lit 32',
          self_count: 100,
        },
        { module: 'acme/other', function: '_o', depth: 0, start: 1, end: 2, self_count: 40 },
      ],
    },
  ],
};

test('the module is credited its own owner row per block; every other owner is not its', () => {
  const c = moduleCredit(report, 'acme/voice');
  assert.equal(c.insn, 200);
  assert.equal(c.per_block, 50);
  assert.equal(c.others_per_block, 110);
  assert.deepEqual(
    c.functions.map((f) => [f.name, f.per_block, f.share]),
    [
      ['_pk_run', 30, 60],
      ['_pk_coef', 10, 20],
    ],
  );
  assert.equal(c.loops.length, 1);
  assert.equal(c.loops[0]!.per_block, 25);
  assert.match(c.loops[0]!.name, /_pk_render depth 0 \+0x10\.\.\+0x30 count lit 32/);
});

test('a module that no pc was credited to costs nothing, not a share of someone else', () => {
  const c = moduleCredit(report, 'acme/absent');
  assert.equal(c.insn, 0);
  assert.equal(c.per_block, 0);
  assert.deepEqual(c.functions, []);
});

test('instructions per sample are per voice: a block renders its frames for each voice', () => {
  assert.equal(perSamplePerVoice(640, 32, 1), 20);
  assert.equal(perSamplePerVoice(640, 32, 4), 5);
  assert.equal(perSamplePerVoice(640, 32, 0), 20);
});

const capture = (rows: NonNullable<CalProfileDoc['dsp_rows']>): CalProfileDoc => ({
  run: {
    dispatch: [
      { module: 'acme/voice', kind: 'machine', row: 3 },
      { module: 'acme/other', kind: 'machine', row: 4 },
    ],
  },
  dsp: { unit: 'insn', blocks: 100 },
  dsp_rows: rows,
});

test('a module has the DSP rows its dispatch names that counted calls, averaged over the captures', () => {
  const rows = moduleRows(
    [
      capture([
        { row: 3, kind: 'machine', calls: 100, sum_cycles: 5000, max_call: 80, max_block: 90 },
        { row: 4, kind: 'machine', calls: 100, sum_cycles: 900, max_call: 9, max_block: 9 },
      ]),
      capture([
        { row: 3, kind: 'machine', calls: 90, sum_cycles: 7000, max_call: 70, max_block: 120 },
        { row: 5, kind: 'machine', calls: 100, sum_cycles: 1, max_call: 1, max_block: 1 },
      ]),
    ],
    'acme/voice',
  );
  assert.deepEqual(rows, [{ row: 3, kind: 'machine', per_block: 60, calls: 95, max_call: 80, max_block: 120 }]);
});

test('the tier totals are the whole DSP; the module has a share of them and no tier of its own', () => {
  const t = tierSplit(
    {
      clock: {},
      blocks: 10,
      icount: 0,
      idle_skipped: 0,
      counted: { fast: 600, block: 300, interpreted: 100 },
      raw: [],
    },
    50,
  );
  assert.equal(t.counted_total, 1000);
  assert.equal(t.module_share_of_counted, 5);
  assert.equal(t.module_tiers, null);
});
