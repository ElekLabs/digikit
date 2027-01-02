// The checks before a pull request: `mise run verify [-- --label NAME]...`.
// Cheap checks: the git hooks, the base of a fork, commit messages, pull request scope. Then level `test`.
// --label NAME: a scope label that a maintainer agreed to (tools/lint/pr-scope.mjs). --help: this text.

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { moduleIdOf, moduleIdsOf, scopeOf } from '../lint/pr-scope.mjs';

const root = fileURLToPath(new URL('../..', import.meta.url));
const UPSTREAM = /[/:]ElekLabs\/digikit(\.git)?\/?$/i;

const run = (command, args) => spawnSync(command, args, { cwd: root, encoding: 'utf8' });

const git = (...args) => {
  const result = run('git', args);
  return result.status === 0 ? result.stdout.trim() : undefined;
};

const failures = [];

const report = (state, name, text) => {
  if (state === 'FAIL') failures.push(name);
  console.log(`${state}  ${name}: ${text}`);
};

function checkHooks() {
  const hook = resolve(root, git('rev-parse', '--git-path', 'hooks/pre-commit') ?? '');
  if (existsSync(hook) && readFileSync(hook, 'utf8').includes('lefthook')) report('ok', 'hooks', 'installed');
  else report('warn', 'hooks', 'git hooks are not installed: run `mise run setup`');
}

// The revision to compare with, or undefined after FAIL. In a fork it comes from the upstream main: a contributor can
// commit on the main of the fork, and then origin/main equals HEAD and nothing is checked.
function checkBase(isUpstream) {
  if (isUpstream) {
    report('ok', 'base', 'origin is ElekLabs/digikit');
    return 'origin/main';
  }
  if (git('fetch', '--quiet', 'https://github.com/ElekLabs/digikit.git', 'main') === undefined) {
    report('warn', 'base', 'could not reach ElekLabs/digikit');
    return 'origin/main';
  }
  const base = git('merge-base', 'HEAD', 'FETCH_HEAD');
  if (base && git('merge-base', '--is-ancestor', base, 'origin/main') !== undefined) {
    report('ok', 'base', 'the main of your fork is new enough');
    return base;
  }
  // A stale fork main still fails: the baselines (tools/lint/ratchet.mjs) always compare with origin/main.
  report(
    'FAIL',
    'base',
    'the main of your fork misses commits that this branch has: sync it (`gh repo sync OWNER/REPO`, or "Sync fork" ' +
      'on GitHub), then `git fetch origin`',
  );
  return undefined;
}

function checkCommits(base) {
  const from = git('merge-base', 'HEAD', base);
  if (!from) return report('FAIL', 'commits', `no common commit with ${base}: run \`git fetch origin\``);
  if (from === git('rev-parse', 'HEAD')) return report('ok', 'commits', 'no commits');
  const commitlint = join(root, 'node_modules/.bin/commitlint');
  if (!existsSync(commitlint)) return report('FAIL', 'commits', 'commitlint is not installed: run `mise run setup`');
  const result = run(commitlint, ['--from', from, '--to', 'HEAD']);
  if (result.status === 0) return report('ok', 'commits', 'messages pass');
  report('FAIL', 'commits', `\n${result.stdout}${result.stderr}`);
}

function checkScope(base, outside, labels) {
  try {
    const { problems, modules } = scopeOf({ base, head: 'HEAD', outside, labels });
    for (const problem of problems) report('FAIL', 'scope', problem);
    if (!problems.length) report('ok', 'scope', `${moduleIdsOf(modules).length} modules changed`);
    return modules;
  } catch (error) {
    report('FAIL', 'scope', error.message);
    return [];
  }
}

const { values } = parseArgs({
  options: { label: { type: 'string', multiple: true, default: [] }, help: { type: 'boolean', default: false } },
});

if (values.help) {
  const lines = readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n');
  console.log(
    lines
      .slice(0, lines.indexOf(''))
      .map((line) => line.replace(/^\/\/ ?/, ''))
      .join('\n'),
  );
  process.exit(0);
}

const isUpstream = UPSTREAM.test(git('remote', 'get-url', 'origin') ?? '');
checkHooks();
let modules = [];
// A stale base would give false problems.
const base = checkBase(isUpstream);
if (base) {
  checkCommits(base);
  modules = checkScope(base, !isUpstream, values.label);
}

const dirty = git('status', '--porcelain');
if (dirty)
  report('warn', 'tree', `${dirty.split('\n').length} uncommitted files: the commit and scope checks do not see them`);

if (failures.length) process.exit(1);

const gate = spawnSync(process.execPath, ['tools/nx/gate.mjs', '--level', 'test'], {
  stdio: 'inherit',
  cwd: root,
  env: { ...process.env, DIGI_GATE_BASE: process.env.DIGI_GATE_BASE ?? base },
});
if (gate.status !== 0) process.exit(gate.status ?? 1);

for (const id of modules.filter((folder) => existsSync(join(root, folder, 'module.toml'))).map(moduleIdOf))
  console.log(`Next, for the changed module: \`mise run module:check ${id}\`. It can need firmware and an emulator.`);
