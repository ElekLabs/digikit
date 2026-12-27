// Which quick tests `test:changed` keeps: the form of a declared input, the own inputs of a task, and the cut over an explain result.
import { describe, expect, it } from 'vitest';
import { concretePattern, localTests, ownPatterns } from '../local-tests.mjs';

describe('concretePattern', () => {
  it('takes a pattern that names a folder or a file', () => {
    for (const p of [
      'runtime/apps/menu/src/**/*.{c,h}',
      'sdk/stories/**/*',
      'devices/*.toml',
      '{workspaceRoot}/vitest.host.config.ts',
    ])
      expect(concretePattern(p), p).toBe(true);
  });

  it('refuses a pattern over whole areas', () => {
    for (const p of [
      '{modules,runtime,services}/**/src/**',
      'sdk/**/*',
      '**/*.ts',
      'modules/*/*/*/src/c/**/*',
      'tsconfig*.json',
      'ports/*-*/**/*.toml',
    ])
      expect(concretePattern(p), p).toBe(false);
  });
});

it('expands the own inputs of a task and leaves those of its dependencies out', () => {
  const inputs = ['mine', '^production', { input: 'production', projects: ['x'] }, { env: 'A' }];
  const named = { mine: ['{projectRoot}/src/**/*', '!{projectRoot}/**/*.md', '{workspaceRoot}/sdk/include/**/*'] };
  expect(ownPatterns(inputs, named, 'packages/a')).toEqual(['packages/a/src/**/*', 'sdk/include/**/*']);
});

describe('localTests', () => {
  const project = (name, root, inputs = []) => ({
    name,
    root,
    tags: ['rust-cached'],
    config: { 'rust-tests': { inputs } },
  });
  const projects = [
    project('menu', 'runtime/menu'),
    project('ui', 'runtime/ui', ['{workspaceRoot}/runtime/menu/src/*.c', '^production']),
    project('broad', 'packages/broad', ['{workspaceRoot}/{runtime,services}/**/*']),
  ];
  const by = (file, pattern) => ({ kind: 'input-file', file, pattern });
  const run = (affected) => localTests({ affected, projects, named: {} });
  const menu = 'runtime/menu/src/a.c';

  it('keeps the changed project and the tasks that name the folder, and counts the rest', () => {
    const result = run({
      'menu:rust-tests': [by(menu, 'runtime/menu/**/*')],
      'ui:rust-tests': [by(menu, 'runtime/menu/src/*.c')],
      'broad:rust-tests': [by(menu, '{runtime,services}/**/*')],
    });
    expect(result.local.map((p) => p.project)).toEqual(['menu', 'ui']);
    expect(result).toMatchObject({ left: 1, wide: null });
  });

  it('does not count a pattern reached through a dependency', () => {
    const result = run({ 'ui:rust-tests': [by(menu, 'runtime/menu/**/*')] });
    expect(result).toMatchObject({ local: [], left: 1 });
  });

  it('runs wide for a file in no project that no task names, and for a dependency change', () => {
    const orphan = run({ 'broad:rust-tests': [by('services/x/a.rs', '{runtime,services}/**/*')] });
    expect(orphan).toMatchObject({ left: 0, wide: 'services/x/a.rs is in no project' });
    expect(orphan.local).toHaveLength(1);
    const lock = run({ 'broad:rust-tests': [{ kind: 'npm-package', package: 'vitest' }] });
    expect(lock.wide).toBe('a dependency changed (npm-package)');
  });
});
