// The overlap verdict (docs/TESTING.md "Re-proving after main moves") on fixtures: common projects, shared interfaces, none.
import { describe, expect, it } from 'vitest';
import { overlapReport, reportLines } from '../overlap.mjs';

const targets = { a: ['test-device--dn2', 'test-device--dt2'], b: ['test-device--dn2'], c: [] };
const run = (over) =>
  overlapReport({
    mainProjects: [],
    branchProjects: ['a'],
    mainFiles: [],
    branchFiles: ['x/a/f.rs'],
    deviceTargetsOf: (p) => targets[p] ?? [],
    ...over,
  });

describe('overlap verdict', () => {
  it('has none when main touched other projects', () => {
    const r = run({ mainProjects: ['b'], mainFiles: ['x/b/g.rs'] });
    expect(r).toMatchObject({ common: [], shared: [], reprove: false, targets: [] });
    expect(reportLines(r, { base: 'b', gated: 'g' }).join('\n')).toContain('overlap: none');
  });

  it('re-proves the device tasks of the common projects only', () => {
    const r = run({ mainProjects: ['a', 'b'], branchProjects: ['a', 'c'] });
    expect(r.common).toEqual(['a']);
    expect(r.targets).toEqual(['a:test-device--dn2', 'a:test-device--dt2']);
  });

  it('counts a shared interface touched on main against every project the branch changes', () => {
    const r = run({ mainFiles: ['sdk/decl/runtime.toml'], branchProjects: ['a', 'b'] });
    expect(r.shared).toEqual(['sdk/decl/']);
    expect(r.reprove).toBe(true);
    expect(r.targets).toEqual(['a:test-device--dn2', 'a:test-device--dt2', 'b:test-device--dn2']);
  });

  it('ignores a shared interface when the branch changes no project', () => {
    expect(run({ mainFiles: ['ports/x'], branchProjects: [], branchFiles: ['docs/a.md'] }).reprove).toBe(false);
  });

  it('lists shared paths on the branch side without counting them', () => {
    const r = run({ branchFiles: ['devices/dn2.toml'] });
    expect(r.branchShared).toEqual(['devices/']);
    expect(r.reprove).toBe(false);
  });

  it('adds the device targets of projects that depend on a common project', () => {
    const r = run({
      mainProjects: ['c'],
      branchProjects: ['c'],
      dependentsOf: (p) => (p === 'c' ? ['a', 'b'] : []),
    });
    expect(r.targets).toEqual(['a:test-device--dn2', 'a:test-device--dt2', 'b:test-device--dn2']);
  });
});
