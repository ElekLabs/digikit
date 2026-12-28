// Which quick tests `test:changed` keeps: the form of a declared input, the own inputs of a task, and the choice per changed file.
import { describe, expect, it } from 'vitest';
import { concretePattern, localTests, ownPatterns } from '../local-tests.mjs';

describe('concretePattern', () => {
  it('takes a pattern that names a folder or a file', () => {
    const ok = ['runtime/apps/menu/src/**/*.{c,h}', 'devices/*.toml', '{workspaceRoot}/vitest.host.config.ts'];
    for (const p of ok) expect(concretePattern(p), p).toBe(true);
  });

  it('refuses a pattern over whole areas, and takes a named area for a file in no project', () => {
    const broad = ['{modules,runtime}/**/src/**', 'sdk/**/*', '**/*.ts', 'tsconfig*.json', 'ports/*-*/**/*.toml'];
    for (const p of broad) expect(concretePattern(p), p).toBe(false);
    expect(concretePattern('ports/*-*/**/*.toml', true)).toBe(true);
    expect(concretePattern('{devices,ports}/**/*', true)).toBe(false);
  });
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
    project('ui', 'runtime/ui', ['{workspaceRoot}/runtime/menu/src/*.c', '{workspaceRoot}/sdk/include/**/*']),
    project('suite', 'runtime/suite', [], ['contract-suite']),
    project('broad', 'packages/broad', ['{workspaceRoot}/{runtime,services}/**/*', '{workspaceRoot}/ports/*-*/**/*']),
    project('tools', 'tools', [], [], 'python-tests'),
    project('workspace', '.', [], [], 'test-host'),
  ];
  const by = (file, pattern) => ({ kind: 'input-file', file, pattern });
  const run = (file, affected) => localTests({ affected, files: [file], projects, named: {} });
  const names = (result) => result.local.map((p) => p.project);
  const menu = 'runtime/menu/src/a.c';
  const wideRead = by(menu, '{runtime,services}/**/*');

  it('gives a changed test file to its suffix, then to its own project', () => {
    const tasks = { 'menu:rust-tests': [], 'workspace:test-host': [], 'tools:python-tests': [] };
    expect(names(run('runtime/menu/tests/a.contract.test.ts', tasks))).toEqual(['workspace']);
    expect(names(run('runtime/menu/tests/a.test.ts', tasks))).toEqual(['menu']);
    expect(names(run('tests/x/test_a.py', tasks))).toEqual(['tools']);
    expect(run('services/x/tests/a.device.test.ts', tasks)).toMatchObject({ local: [], left: 3, wide: null });
  });

  it('runs a source file by its own project and leaves the other readers to CI', () => {
    const result = run(menu, {
      'menu:rust-tests': [by(menu, 'runtime/menu/**/*')],
      'ui:rust-tests': [by(menu, 'runtime/menu/src/*.c')],
      'broad:rust-tests': [wideRead],
    });
    expect(names(result)).toEqual(['menu']);
    // Every affected task is here or counted: a dropped one that is not counted fails this.
    expect(result).toMatchObject({ left: 2, wide: null });
  });

  it('adds the contract suites that read the file', () => {
    const result = run(menu, { 'menu:rust-tests': [wideRead], 'suite:rust-tests': [wideRead] });
    expect(names(result)).toEqual(['menu', 'suite']);
  });

  it('takes the tasks that name the folder when the project has no quick test', () => {
    const result = run(menu, {
      'ui:rust-tests': [by(menu, 'runtime/menu/src/*.c')],
      'broad:rust-tests': [wideRead],
    });
    expect(names(result)).toEqual(['ui']);
    const port = 'ports/dn2-1.11/param.toml';
    const ported = run(port, { 'broad:rust-tests': [by(port, 'ports/*-*/**/*')] });
    expect(ported).toMatchObject({ left: 0, wide: null });
  });

  it('runs wide for a file that nothing covers, not for a doc', () => {
    const orphan = run('services/x/a.rs', { 'broad:rust-tests': [by('services/x/a.rs', '{runtime,services}/**/*')] });
    expect(orphan.wide).toBe('no test is about services/x/a.rs');
    expect(orphan.local).toHaveLength(1);
    const readme = run('services/x/a.md', { 'broad:rust-tests': [by('services/x/a.md', '{runtime,services}/**/*')] });
    expect(readme).toMatchObject({ local: [], left: 1, wide: null });
  });

  it('attributes nothing to a root manifest or lock, and names it', () => {
    const result = run('Cargo.lock', { 'broad:rust-tests': [{ kind: 'npm-package', package: 'vitest' }] });
    expect(result).toMatchObject({ local: [], left: 1, wide: null, locks: ['Cargo.lock'] });
  });
});
