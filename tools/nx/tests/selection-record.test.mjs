// The rule that picked each device run (selection-record.mjs, the `why` of the selection code), over fixture data: no real out/ dirs.
import { describe, expect, it } from 'vitest';
import { recordDir, ruleOf } from '../selection-record.mjs';
import { mergeTests } from '../test-subset.mjs';

describe('the rule of a selected test', () => {
  it('keeps the reasons of a test chosen twice', () => {
    const t = (rule) => ({ project: 'p', file: 'f', targets: [], why: [{ rule, file: 'x' }] });
    const got = mergeTests([t('area'), t('owner'), t('named')]);
    expect(got).toHaveLength(1);
    expect(got[0].why.map((w) => w.rule)).toEqual(['area', 'owner', 'named']);
  });

  it('puts the strongest rule first', () => {
    expect(ruleOf([{ rule: 'basic-check' }, { rule: 'owner' }, { rule: 'affected' }])).toBe('owner');
  });
});

describe('where a run writes its selection record', () => {
  const now = new Date('2026-12-13T10:00:00.000Z');
  it('uses the gate trace dir when there is one, and a dir of its own for a direct gate run', () => {
    expect(recordDir({ env: { DIGI_TRACE_DIR: '/t/x' }, gate: true, root: '/r', now })).toBe('/t/x');
    expect(recordDir({ env: {}, gate: true, root: '/r', now })).toBe(
      '/r/out/runs/gate/2026-12-13T10-00-00-000Z-subset',
    );
  });
  it('writes nothing for a run that is no gate run and has no trace dir', () => {
    expect(recordDir({ env: {}, gate: false, root: '/r', now })).toBeUndefined();
  });
});
