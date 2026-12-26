// tools/devtools/hooks/guard-rules.mjs: the commands the Bash hook blocks, the ones it asks Em about and the ones it lets through.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { answer, check, general, needsEm } from '../hooks/guard-rules.mjs';

let root;
beforeAll(() => {
  root = mkdtempSync(path.join(tmpdir(), 'guard-'));
  mkdirSync(path.join(root, 'tests/patchkit'), { recursive: true });
  mkdirSync(path.join(root, 'config'));
  writeFileSync(path.join(root, 'config/gate.json'), '{"fanOutLimit": 25}');
});
afterAll(() => rmSync(root, { recursive: true, force: true }));

const targets = (n) => Array.from({ length: n }, (_, i) => `test-device--t${i}--dn2`).join(',');

describe('check', () => {
  it.each([
    'sleep 120',
    'sleep 58; sleep 58; tail -3 /tmp/x',
    'sleep 1m; sleep 1',
    'sleep ١٢٠',
    '\u088fsleep 600',
    'uv run pytest tests/patchkit',
    'uv run pytest ""',
    'uv run pytest -k x tests/patchkit::y',
    'python -m tools.devtools.test_outcomes run tests',
    'mise run test:full',
    'node tools/nx/gate.mjs --tier full',
    'tail -f out/runs/x.log',
    'tail -n 5 --follow=name x',
    'cat .nx/cache/terminalOutputs/123456',
    'less out/runs/gate/2026-11-20/run.log',
    'cd lane && cat /work/out/runs/nx/a.log',
    'head -n 500 out/runs/nx/a.log',
    'tail -n +1 out/runs/nx/a.log',
    'tail -1000 .nx/cache/terminalOutputs/9',
    'cat out/runs/nx/a.log | head -n 201',
    'mise run test:all -- --all-affected',
    'node tools/nx/gate.mjs --level test --all-affected',
    'pnpm nx:pilot run-many -t test-device',
    'pnpm nx:pilot run-many --targets=test-device--a--dev',
    'pnpm nx:pilot affected -t test-device,lint',
    'cd tests/patchkit && uv run pytest .',
  ])('blocks %j', (command) => expect(check(command, root)).not.toBeNull());

  it.each([
    'sleep 60',
    'uv run pytest tests/patchkit/test_pk_current.py',
    'uv run pytest --rootdir tests',
    'mise run test',
    'git commit -m "the hook blocks --tier full, test:full and sleep 300"',
    "echo 'tail -f x'",
    'git commit -m "a \\"quoted\\" sleep 120"',
    'tail -n 50 out/runs/nx/a.log',
    'head -n 200 .nx/cache/terminalOutputs/9',
    'tail out/runs/nx/a.log',
    'cat out/runs/nx/a.log | head -n 40',
    'cat out/runs/nx/a.log | grep -n error',
    'node tools/nx/failures.mjs out/runs/nx/a.log',
    'cat docs/TESTING.md',
    'cat out/runs/dev/summary.json',
    "echo 'cat out/runs/nx/a.log'",
    'pnpm nx:pilot run-many -t test-device--a--dev -p core/runtime',
    'pnpm nx:pilot run-many --targets test-device --projects=core/runtime',
    'pnpm nx:pilot run-many -t lint,typecheck',
    'mise run test:changed',
    'mise run test:all',
    'node tools/nx/gate.mjs --level all',
  ])('allows %j', (command) => expect(check(command, root)).toBeNull());

  it('prints a total of sleeps as Python does', () => {
    expect(check('sleep 50; sleep 50.0625', root)).toContain('sleep adds up to 100.062 s');
    expect([general(61), general(1234567), general(1000000.5), general(Infinity)]).toEqual([
      '61',
      '1.23457e+06',
      '1e+06',
      'inf',
    ]);
  });

  it.each(['mise run test:all', 'node tools/nx/gate.mjs --level all', 'node tools/nx/gate.mjs --level=all'])(
    'blocks %j only in a device window',
    (command) => {
      const marker = path.join(root, 'out/device-window');
      mkdirSync(path.dirname(marker), { recursive: true });
      writeFileSync(marker, 'audit\n');
      try {
        expect(check(command, root)).toContain(`${marker} marks a device window`);
        expect(check('node tools/nx/gate.mjs --level test', root)).toBeNull();
      } finally {
        rmSync(marker);
      }
      expect(check(command, root)).toBeNull();
    },
  );
});

describe('needsEm', () => {
  it.each([
    'mise run test:all -- --wide',
    'node tools/nx/gate.mjs --level all --wide',
    'DIGI_GUARD=off node tools/nx/gate.mjs --level all --wide',
    'cd lane && nice node tools/nx/gate.mjs --tier merge --wide > run.log 2>&1',
    `node tools/nx/nx.mjs run-many -t ${targets(26)} -p core/a`,
    'DIGI_GUARD=off mise run test:full',
    'DIGI_GUARD=off node tools/nx/gate.mjs --tier full',
    'DIGI_GUARD=off mise run test:all -- --all-affected',
    'DIGI_GUARD=off pnpm nx:pilot run-many -t test-device',
    "bash -c 'node tools/nx/gate.mjs --level all --wide'",
    'bash -lc "sh -c \'npx nx run-many -t test-device\'"',
    'node tools/nx/gate.mjs --level all \\\n  --wide',
    '(cd lane; node tools/nx/gate.mjs --level all --wide)',
    'node tools/nx/test-subset.mjs --run --wide --why',
    `pnpm nx:pilot run-many -t 'test-device*' -p ${Array.from({ length: 30 }, (_, i) => `p${i}`).join(',')}`,
    'DIGI_DEVICE_RUN_OK="bisect" pnpm nx:pilot run-many -t test-device -p core/a',
    'DIGI_GUARD=off export DIGI_DEVICE_RUN_OK=why',
    'pnpm exec nx run core/a:test-device--x--dn2',
    'npx nx run-many -t test-device -p core/a',
    'cd lane && node_modules/.bin/nx affected --targets=test-device--x--dt2',
  ])('asks for %j', (command) => expect(needsEm(command, root)).not.toBeNull());

  it.each([
    'node tools/nx/gate.mjs --level all',
    'node tools/nx/gate.mjs --level all --wide --explain',
    "git commit -m 'gate.mjs --wide needs a click'",
    'grep -n -- --wide tools/nx/gate.mjs',
    'rg DIGI_DEVICE_RUN_OK= docs',
    'echo node tools/nx/gate.mjs --wide',
    'gh pr create --title gate.mjs --wide',
    'pnpm nx:pilot run-many -t test-device -p core/a,core/b',
    "echo 'open quote",
    `node tools/nx/nx.mjs run-many -t ${targets(3)} -p core/a`,
    'pnpm nx:pilot run core/a:test-device--x--dn2',
    'pnpm exec nx show target core/a:test-device--x--dn2',
    'pnpm exec nx run core/a:lint',
  ])('does not ask for %j', (command) => expect(needsEm(command, root)).toBeNull());
});

describe('answer', () => {
  const event = (command, extra = {}) =>
    Buffer.from(JSON.stringify({ tool_name: 'Bash', tool_input: { command }, cwd: root, ...extra }));

  it('blocks with status 2 and a reason', () => {
    const { code, stdout, stderr } = answer(event('sleep 600'));
    expect([code, stdout]).toEqual([2, '']);
    expect(stderr).toMatch(/^agent_guard: sleep 600 is over 60 s:.*DIGI_GUARD=off only if .*\n$/);
  });

  it('asks Em on stdout with status 0, DIGI_GUARD=off or not', () => {
    for (const prefix of ['', 'DIGI_GUARD=off ']) {
      const { code, stdout } = answer(event(`${prefix}mise run test:all -- --wide`));
      expect(code).toBe(0);
      expect(JSON.parse(stdout).hookSpecificOutput.permissionDecision).toBe('ask');
    }
  });

  it.each([
    ['DIGI_GUARD=off', event('DIGI_GUARD=off sleep 600')],
    ['another tool', event('sleep 600', { tool_name: 'Read' })],
    ['not JSON', Buffer.from('not json')],
    ['not UTF-8', Buffer.from([0xff])],
    ['a byte order mark', Buffer.concat([Buffer.from('\ufeff'), event('sleep 600')])],
    ['a list', Buffer.from('[1]')],
    ['no tool input', Buffer.from('{"tool_name":"Bash","tool_input":null}')],
    ['a cwd that is no text', event('sleep 600', { cwd: 1 })],
  ])('lets the command run: %s', (_, input) => expect(answer(input)).toEqual({ code: 0, stdout: '', stderr: '' }));
});
