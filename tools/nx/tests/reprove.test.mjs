import { describe, expect, it } from 'vitest';
import { builderMoved, gatedHead, provenLines, splitReprove, unreadableLine, unreadableTasks } from '../reprove.mjs';
import { passedGates } from '../selection-record.mjs';

const set = (...a) => new Set(a);

describe('splitReprove', () => {
  it('reruns only tasks that moved and are selected since the gated head', () => {
    const r = splitReprove({
      tasks: ['a', 'b', 'c', 'd'],
      moved: set('a', 'b', 'c'),
      selectedSince: set('a', 'd'),
    });
    expect(r.rerun).toEqual(['a']);
    expect(r.proven).toEqual(['b', 'c']);
  });

  it('keeps a task whose key could not be computed as a rerun', () => {
    const r = splitReprove({ tasks: ['a'], moved: set(), selectedSince: set(), unkeyed: set('a') });
    expect(r.rerun).toEqual(['a']);
  });
});

describe('splitReprove with an unknown cache status', () => {
  it('reruns a task whose status is unknown even when nothing since selects it', () => {
    const r = splitReprove({ tasks: ['a', 'b'], moved: set('b'), selectedSince: set(), unknown: set('a') });
    expect(r.rerun).toEqual(['a']);
    expect(r.proven).toEqual(['b']);
  });
});

describe('unreadable port users', () => {
  const all = ['dt2', 'dn2'];
  const tasks = ['a:test-device--x--dt2', 'a:test-device--x--dn2', 'a:test-conformance'];

  it("keeps the named device's tasks, and those of no device, from being waived", () => {
    const forced = unreadableTasks({ tasks, devices: ['dt2'], all });
    expect(forced).toEqual(['a:test-device--x--dt2', 'a:test-conformance']);
    const r = splitReprove({ tasks, moved: set(...tasks), selectedSince: set(...forced) });
    expect(r.rerun).toEqual(forced);
    expect(r.proven).toEqual(['a:test-device--x--dn2']);
  });

  it('forces nothing when every user was read', () => {
    expect(unreadableTasks({ tasks, devices: [], all })).toEqual([]);
  });

  it('says so when it comes to a full rerun', () => {
    const line = (devices) => unreadableLine({ devices, all, count: 1, stop: new Error('c') });
    expect(line(all)).toContain('nothing waived');
    expect(line(['dt2'])).not.toContain('nothing waived');
  });
});

describe('provenLines', () => {
  it('counts, or lists under why', () => {
    expect(provenLines([], 'abc')).toEqual([]);
    expect(provenLines(['a', 'b'], 'abc')).toHaveLength(1);
    expect(provenLines(['a', 'b'], 'abc', true)).toEqual([
      '  reproved by the gate at abc: a',
      '  reproved by the gate at abc: b',
    ]);
  });
});

// A fake gate history: `name -> { selection, outcome }`; a missing file reads as absent.
const history = (runs) => {
  const files = new Map();
  for (const [name, { selection, outcome }] of Object.entries(runs)) {
    if (selection) files.set(`/g/${name}/selection.json`, JSON.stringify(selection));
    if (outcome) files.set(`/g/${name}/outcome.json`, JSON.stringify(outcome));
  }
  return {
    exists: () => true,
    list: () => Object.keys(runs),
    read: (f) => {
      if (!files.has(f)) throw new Error('absent');
      return files.get(f);
    },
  };
};
const gate = (commit, status, level = 'all') => ({
  selection: { level, commit },
  outcome: status === undefined ? undefined : { commit, status },
});

describe('passedGates', () => {
  it('holds only runs of a device-gate level that ended with status 0 at their own commit, newest first', () => {
    const fs = history({
      a1: gate('aaa', 0),
      a2: gate('bbb', 1), // failed
      a3: gate('ccc', undefined), // aborted: no outcome
      a4: gate('ddd', 0, 'changed'), // not a device gate
      a5: { selection: { level: 'merge', commit: 'eee' }, outcome: { commit: 'fff', status: 0 } }, // another commit
      a6: gate('ggg', 0, 'merge'),
    });
    expect(passedGates('/g', fs).map((p) => p.commit)).toEqual(['ggg', 'aaa']);
  });
});

describe('gatedHead', () => {
  const passed = [{ commit: 'bbbbbbbbbbbb' }, { commit: 'aaaaaaaaaaaa' }];
  const full = (ref) => (ref.startsWith('zz') ? null : ref.padEnd(40, '0'));
  const base = { passed, full };

  it('takes the commit asked for when a passed gate holds it', () => {
    const r = gatedHead({ ...base, from: 'aaaaaaaaaaaa', isAncestor: () => true });
    expect(r.commit).toBe('aaaaaaaaaaaa'.padEnd(40, '0'));
  });

  it('refuses a commit with no passed gate and names what the history holds', () => {
    const r = gatedHead({ ...base, from: 'cccccccccccc', isAncestor: () => true });
    expect(r.error).toContain('bbbbbbbbbbbb, aaaaaaaaaaaa');
  });

  it('refuses a passed commit that is not an ancestor of HEAD', () => {
    expect(gatedHead({ ...base, from: 'aaaaaaaaaaaa', isAncestor: () => false }).error).toContain('not an ancestor');
  });

  it('refuses a ref that does not resolve', () => {
    expect(gatedHead({ ...base, from: 'zz', isAncestor: () => true }).error).toContain('does not resolve');
  });

  it('defaults to the newest passed gate that is an ancestor of HEAD', () => {
    const r = gatedHead({ ...base, isAncestor: (sha) => sha.startsWith('aaaa') });
    expect(r.commit).toBe('aaaaaaaaaaaa'.padEnd(40, '0'));
  });

  it('fails with no default when no passed gate is an ancestor', () => {
    expect(gatedHead({ ...base, isAncestor: () => false }).error).toContain('run the gate or pass --reprove-from');
    expect(gatedHead({ passed: [], full, isAncestor: () => true }).error).toContain('no passed gate');
  });
});

describe('builderMoved', () => {
  const builder = 'packages/patchkit-build/src/build/canon.rs';
  const blob = (o) => `runtime/core/build/${o}.dko.json`;
  const same = { before: { [blob('a')]: '1' }, after: { [blob('a')]: '1' } };
  const moved = { before: { [blob('a')]: '1' }, after: { [blob('a')]: '2' } };

  it('waives as today without a builder change (a builder test source is none)', () => {
    expect(builderMoved({ files: ['modules/x/y.c'], ...moved })).toBeUndefined();
    expect(builderMoved({ files: ['packages/patchkit-build/src/build/canon/tests.rs'], ...moved })).toBeUndefined();
  });
  it('waives as today when the builder change moved no object', () => {
    expect(builderMoved({ files: [builder], ...same })).toBeUndefined();
  });
  it('waives nothing when an object moved with its folder untouched', () => {
    expect(builderMoved({ files: [builder], ...moved })).toMatch(/moved runtime\/core\/build\/a\.dko\.json/);
  });
  it('waives as today when the moved object has its own sources changed', () => {
    expect(builderMoved({ files: [builder, 'runtime/core/a.c'], ...moved })).toBeUndefined();
  });
  it('waives nothing when the packer changed', () => {
    expect(builderMoved({ files: ['packages/patchkit-module/src/dkm.rs'], ...same })).toMatch(/packer/);
  });
  it("waives nothing when the branch's own builder change is not in main's index", () => {
    expect(builderMoved({ files: [builder], ...same, ownBuilder: true })).toMatch(/branch changes the builder/);
  });
  it('waives nothing when an index could not be read', () => {
    expect(builderMoved({ files: [builder], unreadable: 'no objects index for abc' })).toMatch(/could not be read/);
  });
});
