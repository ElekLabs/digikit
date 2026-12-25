// tools/devtools/hooks/readonly-policy.mjs: what a read-only agent may run.
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { answer } from '../hooks/readonly-policy.mjs';

const ROOT = fileURLToPath(new URL('../../..', import.meta.url)).replace(/\/$/, '');

const ask = (input, args = []) => answer(args, async () => Buffer.from(input));
const run = (command, args) => ask(JSON.stringify({ tool_name: 'Bash', tool_input: { command } }), args);
const ARCHITECT = ['--profile', 'architect'];

describe('read-only Bash filter', () => {
  it.each([
    'git status',
    'git --no-pager --literal-pathspecs --no-optional-locks log --oneline -5',
    'git diff HEAD^ -- a.txt',
    'git show HEAD:docs/TESTING.md',
    'git blame -L 1,2 README.md',
    'git ls-files',
    'git ls-tree HEAD',
    'git merge-base HEAD main',
    'git rev-parse HEAD',
    'git diff-tree -r HEAD',
    'git diff-index HEAD',
    'git diff-files',
    'git grep -nil -e "a b" -A3 -B 2 --max-count=1 -- "*.py"',
    'git grep -n -- -x',
    'git log --grep="a b"',
    `git -C ${ROOT} status`,
    `git -C ${ROOT}/tools/devtools log`,
    'pnpm nx:pilot show target core/a:lint --check tools/x.py --json',
    'pnpm nx:pilot show projects --affected --base=origin/main --head HEAD --verbose',
    'pnpm nx:pilot show project tools',
  ])('allows %j', async (command) => {
    expect(await run(command)).toEqual({ code: 0, stdout: '{}\n', stderr: '' });
  });

  it.each([
    ['git push', 'subcommand is not on the reviewer allowlist'],
    ['git', 'subcommand is not on'],
    ['ls', 'only read-only Git commands'],
    ['/usr/bin/git status', 'only read-only Git commands'],
    ['git -c core.pager=x log', 'subcommand is not on'],
    ['git log -c', 'configuration overrides'],
    ['git log -c=x', 'configuration overrides'],
    ['git log --config-env=a=B', 'execution/configuration overrides'],
    ['git log --exec-path=/tmp', 'abbreviation of'],
    ['git log -p', 'not allowed'],
    ['git diff --no-index a b', 'forbidden option'],
    ['git diff --no-ind a b', 'forbidden option'],
    ['git log --ext', 'forbidden option'],
    ['git log --te', 'forbidden option'],
    ['git log --pag', 'forbidden option'],
    ['git log --ou=x', 'forbidden option'],
    ['git log --open=vim', 'forbidden option'],
    ['git log --output-indicator-new=x', 'write output files'],
    ['git log -Ovim', 'run a program'],
    ['git grep -Ovim x', 'git grep option -Ovim'],
    ['git grep -nO x', 'git grep option -nO'],
    ['git grep --open-files-in-pager=vim x', 'not on the allowlist'],
    ['git grep -e -Ovim', 'run a program'],
    ['git status; rm x', 'shell operators'],
    ['git status && rm x', 'shell operators'],
    ['git log | sh', 'shell operators'],
    ['git log > x', 'shell operators'],
    ['git log\nrm x', 'shell operators'],
    ['git log `id`', 'shell operators'],
    ['git log "$(id)"', 'shell operators'],
    ['git log $HOME', "unquoted '$'"],
    ['git log "$HOME"', "unquoted '$'"],
    ['git log *.py', "unquoted '*'"],
    ['git log ~', "unquoted '~'"],
    ['git log {a,b}', "unquoted '{'"],
    ['git log !x', "unquoted '!'"],
    ["git log 'open", 'could not be parsed'],
    ['git -C', 'requires a directory'],
    ['git -C /tmp status', 'must name a worktree'],
    [`git -C ${ROOT}/.. status`, 'must name a worktree'],
    [`git -C ${ROOT} -C ${ROOT} status`, 'subcommand is not on'],
    ['pnpm nx:pilot run core/a:lint', 'only read-only Git commands'],
    ['pnpm nx:pilot show graph', 'show target|project|projects'],
    ['pnpm nx:pilot show project tools --web', 'nx show option --web'],
    ['uv run python -m tools.coldfire.fw fn x', 'only read-only Git commands'],
    ['', 'missing command'],
    ['   ', 'missing command'],
  ])('refuses %j', async (command, reason) => {
    const { code, stdout, stderr } = await run(command);
    expect([code, stdout]).toEqual([2, '']);
    expect(stderr).toContain('Blocked reviewer Bash command: ');
    expect(stderr).toContain(reason);
  });

  it('refuses the repository of another checkout', async () => {
    const other = mkdtempSync(path.join(tmpdir(), 'foreign-'));
    try {
      expect((await run(`git -C ${other} status`)).code).toBe(2);
    } finally {
      rmSync(other, { recursive: true });
    }
  });

  it('gives the architect the firmware queries and no other addition', async () => {
    expect((await run('uv run python -m tools.coldfire.fw callers 0x10', ARCHITECT)).code).toBe(0);
    expect((await run('git status', ARCHITECT)).code).toBe(0);
    for (const command of [
      'uv run python -m tools.coldfire.fw build',
      'uv run python -m tools.coldfire.fw',
      'uv sync',
    ]) {
      const { code, stderr } = await run(command, ARCHITECT);
      expect(code).toBe(2);
      expect(stderr).toContain('Blocked architect Bash command: ');
    }
  });

  it.each([['--profile'], ['--profile', 'other'], ['architect']])(
    'refuses the arguments %j without reading input',
    async (...args) => {
      const result = await answer(args, () => Promise.reject(new Error('read')));
      expect(result.stderr).toBe('Blocked reviewer Bash command: hook was configured with an unknown profile\n');
    },
  );

  it.each([
    ['not json', 'not valid JSON'],
    ['', 'not valid JSON'],
    ['[1]', 'missing command'],
    ['null', 'missing command'],
    ['{"tool_input":null}', 'missing command'],
    ['{"tool_input":{"command":1}}', 'missing command'],
  ])('refuses the input %j', async (input, reason) => {
    const { code, stderr } = await ask(input);
    expect(code).toBe(2);
    expect(stderr).toContain(reason);
  });

  it('refuses when it fails', async () => {
    const failed = await answer([], () => Promise.reject(new Error('no stdin')));
    expect(failed).toEqual({
      code: 2,
      stdout: '',
      stderr: 'Blocked reviewer Bash command: the filter failed: no stdin\n',
    });
    expect((await run('git -C "a\u0000" status')).code).toBe(2);
  });
});
