// Which quick tests `test:changed` keeps: the form of a declared input, the own inputs of a task, and the choice per changed file.
import { describe, expect, it } from 'vitest';
import { concretePattern, folderFiles, localTests, ownPatterns, untestedNote } from '../local-tests.mjs';

describe('concretePattern', () => {
  it('takes a pattern that names a folder or a file', () => {
    const ok = ['runtime/apps/menu/src/**/*.{c,h}', 'devices/*.toml', '{workspaceRoot}/vitest.host.config.ts'];
    for (const p of ok) expect(concretePattern(p), p).toBe(true);
  });

  it('refuses a pattern over whole areas', () => {
    const broad = ['{modules,runtime}/**/src/**', 'sdk/**/*', '**/*.ts', 'tsconfig*.json', 'ports/*-*/**/*.toml'];
    for (const p of broad) expect(concretePattern(p), p).toBe(false);
  });
});

it('counts both ends of a rename, so the old folder is tested too', () => {
  const git = (root, ...args) => {
    if (args[0] === 'merge-base') return ['abc'];
    if (args[0] === 'ls-files') return [];
    return args.includes('--no-renames') ? ['a/old.rs', 'b/new.rs'] : ['b/new.rs'];
  };
  expect(folderFiles('.', 'main', undefined, git)).toEqual(['a/old.rs', 'b/new.rs']);
});

it('expands the own inputs of a task and leaves those of its dependencies out', () => {
  const inputs = ['mine', '^production', { input: 'production', projects: ['x'] }, { env: 'A' }];
  const named = { mine: ['{projectRoot}/src/**/*', '!{projectRoot}/**/*.md', '{workspaceRoot}/sdk/include/**/*'] };
  expect(ownPatterns(inputs, named, 'packages/a')).toEqual(['packages/a/src/**/*', 'sdk/include/**/*']);
});

describe('localTests', () => {
  const project = (name, root, inputs = [], tags = [], target = 'rust-tests') => ({
    name,
    root,
    tags: ['rust-cached', ...tags],
    config: { [target]: { inputs } },
  });
  const projects = [
    project('menu', 'runtime/menu'),
    project('ui', 'runtime/ui', ['{workspaceRoot}/runtime/menu/src/*.c']),
    project(
      'suite',
      'runtime/suite',
      ['{workspaceRoot}/runtime/menu/src/*.c', '{workspaceRoot}/{runtime,services}/**/*'],
      ['contract-suite'],
    ),
    project('tools', 'tools', [], [], 'python-tests'),
    project('workspace', '.', [], [], 'test-host'),
  ];
  const by = (file, pattern) => ({ kind: 'input-file', file, pattern });
  const run = (file, affected) => localTests({ affected, files: [file], projects, named: {} });
  const names = (result) => result.local.map((p) => p.project);
  const menu = 'runtime/menu/src/a.c';

  it('gives a changed test file to its suffix, then to its own project', () => {
    const tasks = { 'menu:rust-tests': [], 'workspace:test-host': [], 'tools:python-tests': [] };
    expect(names(run('runtime/menu/tests/a.contract.test.ts', tasks))).toEqual(['workspace']);
    expect(names(run('runtime/menu/tests/a.test.ts', tasks))).toEqual(['menu']);
    expect(names(run('tests/x/test_a.py', tasks))).toEqual(['tools']);
    expect(run('services/x/tests/a.device.test.ts', tasks)).toMatchObject({ local: [], left: 3, untested: [] });
  });

  it('runs a source file by its own project and the suites that name its folder, and counts the rest', () => {
    const result = run(menu, {
      'menu:rust-tests': [by(menu, 'runtime/menu/**/*')],
      'ui:rust-tests': [by(menu, 'runtime/menu/src/*.c')],
      'suite:rust-tests': [by(menu, 'runtime/menu/src/*.c')],
    });
    expect(names(result)).toEqual(['menu', 'suite']);
    // Every affected task is here or counted: a dropped one that is not counted fails this.
    expect(result).toMatchObject({ left: 1, untested: [] });
  });

  it('picks the Python tests only for files py_select reacts to', () => {
    const tasks = { 'tools:python-tests': [] };
    expect(run('tools/nx/a.mjs', tasks)).toEqual({ local: [], left: 1, untested: ['tools/nx/a.mjs'] });
    expect(names(run('tools/devtools/a.py', tasks))).toEqual(['tools']);
    expect(names(run('tools/sharc_dev/sharc_core/subset_allowlist.json', tasks))).toEqual(['tools']);
  });

  it('leaves a file without its own test to CI and names it, a broad read of a suite too', () => {
    const port = 'ports/dn2-1.11/param.toml';
    const result = run(port, {
      'ui:rust-tests': [by(port, 'ports/*-*/**/*')],
      'suite:rust-tests': [by(port, '{runtime,services}/**/*')],
    });
    expect(result).toEqual({ local: [], left: 2, untested: [port] });
    expect(run('services/x/a.md', {}).untested).toEqual([]);
  });
});

it('notes the files without a test by folder, the five largest and a count of the rest', () => {
  const files = ['a/b/c/1', 'a/b/2', 'c/3', 'd/e/4', 'f/g/5', 'h/i/6', 'j/k/7', 'Cargo.lock'];
  expect(untestedNote(files)).toBe(
    '8 changed files have no test of their own: a/b (2), c (1), d/e (1), f/g (1), h/i (1), and 2 more',
  );
});
