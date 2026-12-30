// The rerun hint: failing tests parsed from captured failure text, and the command by how the target forwards arguments.
import { describe, expect, it } from 'vitest';
import { closingLines, newTally, NxCompactor, PASSED_TASK_LINE, tallyLine } from '../failures.mjs';
import { failedTests, rerunHint, shellQuote, targetOf } from '../rerun.mjs';
import { mkdtempSync, writeFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const nextest = `
        FAIL [   0.021s] ( 1/9) patchkit::bin/patchkit rules::tests::keeps_order
        FAIL [   0.030s] ( 2/9) patchkit::rules rules_integration::bad_hash
        PASS [   0.010s] ( 3/9) patchkit::rules fine
------------
     Summary [   0.5s] 9 tests run: 7 passed, 2 failed
        FAIL [   0.021s] patchkit::bin/patchkit rules::tests::keeps_order
`;
const vitest = ` FAIL  dk-session  src/frame.test.ts > frame > rejects a short header [x]
AssertionError: expected 1 to be 2
 FAIL  src/other.test.ts > top-level it
`;
const pytest = `
=========== short test summary info ============
FAILED tests/tools/test_a.py::TestX::test_one - AssertionError: no
FAILED tests/tools/test_b.py::test_two
`;

describe('failedTests', () => {
  it('reads nextest names, once each, any running or summary line', () => {
    expect(failedTests(nextest)).toEqual({
      kind: 'nextest',
      names: ['rules::tests::keeps_order', 'rules_integration::bad_hash'],
    });
  });
  it('reads Vitest files and test names', () => {
    expect(failedTests(vitest)).toEqual({
      kind: 'vitest',
      names: ['frame > rejects a short header [x]', 'top-level it'],
      files: ['src/frame.test.ts', 'src/other.test.ts'],
    });
  });
  it('reads pytest node ids', () => {
    expect(failedTests(pytest)).toEqual({
      kind: 'pytest',
      names: ['tests/tools/test_a.py::TestX::test_one', 'tests/tools/test_b.py::test_two'],
    });
  });
  it('finds nothing in a compile error', () => {
    expect(failedTests('error[E0308]: mismatched types\n  --> a.rs:1')).toBeUndefined();
  });
});

describe('rerunHint', () => {
  it('forwards name filters through nx:pilot for a forwarding target', () => {
    expect(rerunHint('patchkit:rust-tests', nextest, { command: 'cargo nextest run' })).toBe(
      'rerun only these: pnpm nx:pilot run patchkit:rust-tests --skip-nx-cache -- rules::tests::keeps_order rules_integration::bad_hash',
    );
  });
  it('gives the own command with a regex for a target that drops arguments', () => {
    const hint = rerunHint('dk-session:test-host', vitest, {
      command: 'pnpm exec vitest run --project dk-session',
      forwardAllArgs: false,
    });
    expect(hint).toBe(
      "rerun only these: pnpm exec vitest run --project dk-session src/frame.test.ts src/other.test.ts -t 'rejects a short header \\[x\\]|top-level it'",
    );
  });
  it('passes pytest node ids', () => {
    expect(rerunHint('tools:python-tests', pytest, { command: 'uv run pytest' })).toContain(
      '-- tests/tools/test_a.py::TestX::test_one tests/tools/test_b.py::test_two',
    );
  });
  it('says nothing without a failing test or a command', () => {
    expect(rerunHint('p:t', 'boom', { command: 'x' })).toBeUndefined();
    expect(rerunHint('p:t', nextest, {})).toBeUndefined();
  });
  it('quotes what the shell would split', () => {
    expect(shellQuote("a b'c")).toBe("'a b'\\''c'");
    expect(shellQuote('a::b/c.rs')).toBe('a::b/c.rs');
  });
});

describe('rerunHint for a target that drops arguments', () => {
  const graphWith = (name, node) => {
    const file = join(mkdtempSync(join(tmpdir(), 'rerun-')), 'graph.json');
    writeFileSync(file, JSON.stringify({ nodes: { [name]: node } }));
    return file;
  };
  // The real project.json of @digi/web: its test-host target sets an env and a cwd.
  const real = JSON.parse(readFileSync(new URL('../../../apps/web/project.json', import.meta.url), 'utf8'));
  const web = { data: { root: 'apps/web', targets: real.targets } };
  it('prints the target env and cwd with the command, from the real project.json', () => {
    const target = targetOf('web:test-host', graphWith('web', web));
    expect(target.env).toEqual({ DIGI_FW_EMU_SOCKET: '' });
    const hint = rerunHint('web:test-host', vitest, target);
    expect(hint).toContain(
      "DIGI_FW_EMU_SOCKET='' pnpm exec vitest run --config vitest.host.config.ts --project web-transfer",
    );
    expect(hint).toContain('src/frame.test.ts');
  });
  it('prints a cwd other than the workspace root, and nothing when the target cannot be reproduced', () => {
    const at = (options) => {
      const node = {
        data: {
          root: 'pkg/a',
          targets: { t: { options: { command: 'vitest run', forwardAllArgs: false, ...options } } },
        },
      };
      return rerunHint('a:t', vitest, targetOf('a:t', graphWith('a', node)));
    };
    expect(at({ cwd: '{projectRoot}' })).toMatch(/^rerun only these: cd pkg\/a && vitest run /);
    expect(at({ cwd: '{workspaceRoot}' })).toMatch(/^rerun only these: vitest run /);
    expect(at({ envFile: '.env' })).toBeUndefined();
    expect(at({ cwd: '{other}' })).toBeUndefined();
  });
});

describe('NxCompactor', () => {
  it('prints the hint under the failure block of a failed task only', () => {
    const lines = [];
    const c = new NxCompactor({ print: (l) => lines.push(l), hint: (id) => `hint for ${id}` });
    c.push('> nx run p:t\n FAIL  a.test.ts > x\nboom\n✖  nx run p:t\n✔  nx run q:u\n');
    c.end(1);
    expect(lines.filter((l) => l.includes('hint for'))).toEqual(['  hint for p:t']);
  });

  it('prints no line for a passed task, and counts the cached ones in the summary', () => {
    const lines = [];
    const c = new NxCompactor({ print: (l) => lines.push(l) });
    c.push('✔  nx run a:t\n✔  nx run b:t  [local cache]\n');
    c.end(0);
    expect(lines).toEqual(['nx: 2 ok (1 cached), 0 failed, 0 s']);
  });
});

describe('tallyLine', () => {
  it('counts passed tasks and lists failed ones once, tagged or not', () => {
    const tally = newTally();
    for (const line of [
      '✔ a:test  [local cache]  at 1 s',
      '[host] ✔ b:lint  at 2 s',
      '✖ c:test  at 3 s',
      '[host] ✖ c:test  at 3 s',
      'unrelated output',
    ])
      tallyLine(tally, line);
    expect(tally).toEqual({ ok: 2, failed: ['c:test'] });
  });
});

describe('tallyLine on the compactor output', () => {
  it('counts what the compactor prints for passed and failed tasks', () => {
    const printed = [];
    const compactor = new NxCompactor({ print: (l) => printed.push(l), ticks: true });
    compactor.push('✔  nx run a:ok  [local cache]\n✔  nx run a:plain\n✖  nx run proj:target\n');
    compactor.end(1);
    const passed = printed.filter((l) => l.startsWith('✔'));
    expect(passed).toEqual([expect.stringMatching(PASSED_TASK_LINE), expect.stringMatching(PASSED_TASK_LINE)]);
    expect(passed[0]).toContain('[local cache]');
    expect(passed[1]).not.toContain('[');
    const tally = newTally();
    for (const l of printed) tallyLine(tally, `[host] ${l}`);
    expect(tally).toEqual({ ok: 2, failed: ['proj:target'] });
  });
});

describe('closingLines', () => {
  it('ends a failing gate with each failed task, its rerun command and the details file', () => {
    const tally = newTally();
    for (const line of ['✖ a:test  at 3 s', '  | boom', '  rerun only these: pnpm test a', '✖ b:lint  at 4 s']) {
      tallyLine(tally, line);
    }
    expect(closingLines(1, [tally], 'd.txt')).toEqual([
      'gate: failed: a:test',
      '  rerun only these: pnpm test a',
      'gate: failed: b:lint',
      'gate: failed; details in d.txt',
    ]);
    expect(closingLines(0, [tally], 'd.txt')).toEqual(['gate: passed; details in d.txt']);
  });
});
