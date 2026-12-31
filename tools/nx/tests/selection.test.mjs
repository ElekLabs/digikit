// The calls the gate makes of a selection (gate-selection.mjs), the files it reads as changed, and the object check of a gate run.
import { describe, expect, it } from 'vitest';
import { changedObjects, objectChangeMessage } from '../object-state.mjs';
import { changedFiles, invocations } from '../gate-selection.mjs';

describe('changedFiles', () => {
  const git = (_root, ...args) =>
    args[0] === 'diff'
      ? ['tools/a.mjs']
      : ['runtime/platform/dsp-link/host/target/x', 'runtime/platform/dsp-link/host/AGENTS.md'];
  it('leaves untracked files out of the gate selection and counts them', () => {
    expect(changedFiles('.', 'main', { untracked: false, git })).toEqual({
      files: ['tools/a.mjs'],
      ignoredUntracked: 2,
    });
  });
  it('keeps a tracked edit and, by hand, the untracked files', () => {
    expect(changedFiles('.', 'main', { git }).files).toHaveLength(3);
  });
  it('diffs against a head commit and ignores the working tree and untracked files', () => {
    const calls = [];
    const record = (_root, ...args) => {
      calls.push(args);
      return args[0] === 'merge-base' ? ['mergebase'] : ['tools/a.mjs'];
    };
    expect(changedFiles('.', 'x', { head: 'y', git: record })).toEqual({ files: ['tools/a.mjs'], ignoredUntracked: 0 });
    expect(calls).toEqual([
      ['merge-base', 'x', 'y'],
      ['diff', '--name-only', 'mergebase', 'y'],
    ]);
  });
});

describe('committed objects during a gate run', () => {
  const state = (o) => new Map(Object.entries(o));

  it('reports a rewritten and a removed object, not a new one', () => {
    const before = state({ 'a/build/x.dko.json': '1', 'b/build/y.dko.json': '2', 'c/build/z.dko.json': '3' });
    const after = state({ 'a/build/x.dko.json': '1', 'b/build/y.dko.json': '9', 'd/build/w.dko.json': '4' });
    expect(changedObjects(before, after)).toEqual(['b/build/y.dko.json', 'c/build/z.dko.json']);
  });

  it('is silent when nothing moved and names the files and the fix when something did', () => {
    expect(changedObjects(state({ a: '1' }), state({ a: '1' }))).toEqual([]);
    expect(objectChangeMessage([])).toBe('');
    const message = objectChangeMessage(['runtime/core/build/runtime.dko.json']);
    expect(message).toContain('runtime/core/build/runtime.dko.json');
    expect(message).toContain('build --tree runtime');
  });
});

describe('invocations of a device selection', () => {
  const projects = [
    {
      name: 'core/runtime-machines-tests',
      targets: ['test-device--equiv--dn2', 'test-device--equiv--dt2', 'test-device--dn2'],
    },
    { name: 'core/services/fx-tests', targets: ['test-device--fx-pages--dn2', 'test-device--fx-pages--dt2'] },
    { name: 'core/runtime-tests', targets: ['test-device--dn2', 'test-device--reload--dn2'] },
  ];
  const pair = (project, target) => ({ project, target });

  it('puts per-file device runs of several projects in one call', () => {
    const pairs = [
      pair('core/runtime-machines-tests', 'test-device--equiv--dn2'),
      pair('core/services/fx-tests', 'test-device--fx-pages--dn2'),
      pair('core/services/fx-tests', 'test-device--fx-pages--dt2'),
      pair('core/runtime-tests', 'test-device--reload--dn2'),
    ];
    const calls = invocations(pairs, projects);
    expect(calls).toHaveLength(1);
    expect(calls[0].slice(0, 2)).toEqual(['run-many', '-t']);
    expect(calls[0][2].split(',').toSorted()).toEqual(pairs.map((p) => p.target).toSorted());
  });

  it('keeps a generic name that a project of the call defines without selecting it in its own call', () => {
    const pairs = [
      pair('core/runtime-tests', 'test-device--dn2'),
      pair('core/runtime-machines-tests', 'test-device--equiv--dn2'),
    ];
    expect(invocations(pairs, projects)).toEqual([
      ['run-many', '-t', 'test-device--equiv--dn2', '-p', 'core/runtime-machines-tests'],
      ['run-many', '-t', 'test-device--dn2', '-p', 'core/runtime-tests'],
    ]);
  });

  it('runs the product of a call as exactly the selection', () => {
    const pairs = [
      pair('core/runtime-machines-tests', 'test-device--equiv--dn2'),
      pair('core/runtime-tests', 'test-device--reload--dn2'),
      pair('core/runtime-machines-tests', 'test-device--dn2'),
      pair('core/runtime-tests', 'test-device--dn2'),
    ];
    const ran = new Set();
    for (const [, , ts, , ps] of invocations(pairs, projects))
      for (const n of ps.split(','))
        for (const t of ts.split(',')) if (projects.find((x) => x.name === n).targets.includes(t)) ran.add(`${n}:${t}`);
    expect([...ran].toSorted()).toEqual(pairs.map((p) => `${p.project}:${p.target}`).toSorted());
  });
});
