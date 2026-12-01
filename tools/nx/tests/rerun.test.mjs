// The rerun hint: failing tests parsed from captured failure text, and the command by how the target forwards arguments.
import { describe, expect, it } from 'vitest';
import { NxCompactor } from '../failures.mjs';
import { failedTests, rerunHint, shellQuote } from '../rerun.mjs';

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

describe('NxCompactor', () => {
  it('prints the hint under the failure block of a failed task only', () => {
    const lines = [];
    const c = new NxCompactor({ print: (l) => lines.push(l), hint: (id) => `hint for ${id}` });
    c.push('> nx run p:t\n FAIL  a.test.ts > x\nboom\n✖  nx run p:t\n✔  nx run q:u\n');
    c.end(1);
    expect(lines.filter((l) => l.includes('hint for'))).toEqual(['  hint for p:t']);
  });
});
