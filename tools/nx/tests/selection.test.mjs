// The calls `test:subset` makes of a selection (test-subset.mjs), the files it reads as changed, and the object check of a gate run.
import { describe, expect, it } from 'vitest';
import { changedObjects, objectChangeMessage } from '../object-state.mjs';
import {
  changedFiles,
  excludingDependencies,
  invocations,
  prebuildPairs,
  taskListProblems,
  withBasicDeviceRuns,
} from '../test-subset.mjs';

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

describe('prebuildPairs', () => {
  const projects = [
    { name: 'plusdrive-format', targets: ['cli', 'test'] },
    { name: 'daemons', targets: ['build'] },
    { name: 'app', targets: ['test-device', 'cli'] },
  ];
  const pairs = [{ project: 'app', target: 'test-device' }];
  it('is the task graph minus the selected tasks, as project and target pairs', () => {
    const ids = ['app:test-device', 'plusdrive-format:cli', 'daemons:build', 'daemons:build', 'app:cli'];
    expect(prebuildPairs(ids, pairs, projects)).toEqual([
      { project: 'plusdrive-format', target: 'cli' },
      { project: 'daemons', target: 'build' },
      { project: 'app', target: 'cli' },
    ]);
  });
  it('leaves out ids of a target the project does not define', () => {
    expect(prebuildPairs(['daemons:nope', 'daemons:build:production'], [], projects)).toEqual([]);
  });
  it('builds exact Nx calls; the device run repeats the selection with dependencies excluded', () => {
    const deps = prebuildPairs(['plusdrive-format:cli', 'daemons:build'], [], projects);
    expect(invocations(deps, projects)).toEqual([['run-many', '-t', 'cli,build', '-p', 'plusdrive-format,daemons']]);
    expect(excludingDependencies(invocations(pairs, projects))).toEqual([
      ['run-many', '-t', 'test-device', '-p', 'app', '--excludeTaskDependencies'],
    ]);
  });
});

describe('withBasicDeviceRuns', () => {
  it('replaces the basic device check aggregate by its device runs, once each', () => {
    const pairs = [
      { project: 'a', target: 'test-device--x--d1' },
      { project: 'gate-device-check-basic', target: 'device' },
    ];
    expect(withBasicDeviceRuns(pairs, ['a:test-device--x--d1', 'b:test-device--x--d1'])).toEqual([
      { project: 'a', target: 'test-device--x--d1' },
      { project: 'b', target: 'test-device--x--d1' },
    ]);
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

describe('taskListProblems', () => {
  const pairs = [{ project: 'core/runtime-tests', target: 'test-device--reload--dn2' }];
  it('is empty when the graph is the selection', () => {
    expect(taskListProblems(['core/runtime-tests:test-device--reload--dn2'], pairs)).toEqual({
      extra: [],
      missing: [],
    });
  });
  it('names an unselected task and a missing one', () => {
    expect(taskListProblems(['core/runtime-machines-tests:test-device--dn2'], pairs)).toEqual({
      extra: ['core/runtime-machines-tests:test-device--dn2'],
      missing: ['core/runtime-tests:test-device--reload--dn2'],
    });
  });
});

describe('taskListProblems on the real graph shape', () => {
  const ids = [
    'emulator-checkpoint-tests:test-device--ev',
    'emulator-reply-tests:test-device--ev',
    'core/digikit-menu-memory-tests:test-device--ev',
  ];
  const pairs = ids.map((id) => ({ project: id.split(':')[0], target: id.split(':')[1] }));
  it('passes for the selection itself', () => {
    expect(taskListProblems(ids, pairs)).toEqual({ extra: [], missing: [] });
  });
  it('names a dropped target as missing and an added one as extra', () => {
    expect(taskListProblems(ids, pairs.slice(1))).toEqual({ extra: [ids[0]], missing: [] });
    expect(taskListProblems(ids.slice(1), pairs)).toEqual({ extra: [], missing: [ids[0]] });
  });
});
