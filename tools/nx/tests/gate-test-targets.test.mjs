import { describe, expect, it } from 'vitest';
import { gateTestTargets, unplacedTestTargets } from '../test-levels.mjs';

describe('gateTestTargets', () => {
  const table = {
    a: { level: 'test' },
    b: { level: 'integration', gate: 'toolchain' },
    c: { level: 'e2e' },
    d: { level: 'unknown', gate: 'check' },
  };

  it('takes an entry with a level and no gate reason', () => {
    expect(gateTestTargets(table)).toEqual(['a', 'c']);
  });

  it('throws, naming the entry, when it has no level and no gate reason', () => {
    expect(() => gateTestTargets({ ...table, e: { level: 'unknown' } })).toThrow(/\be has no level/);
  });

  it('throws, naming the entry, on a gate reason outside the closed set', () => {
    expect(() => gateTestTargets({ ...table, f: { level: 'test', gate: 'later' } })).toThrow(/\bf has gate 'later'/);
  });
});

describe('unplacedTestTargets', () => {
  const target = (command) => ({ options: { command } });
  const project = (config, tags = []) => ({ name: 'p', tags, config });

  it('names a target that runs tests and has no level', () => {
    const found = unplacedTestTargets([
      project({
        'rust-lint-tests': target('cargo nextest run -p x'),
        'unit-run': target('vitest run --project a'),
        'rust-tests': target('cargo test --lib'),
        'test-host': target('vitest run'),
        'vitest-host': target('node tools/nx/check-vitest-names.mjs'),
        build: target('cargo build --target-dir out/test'),
        'check-names': target('node tools/nx/check-vitest-names.mjs'),
        chained: target('cargo +1.98 test -p x && echo done'),
      }),
    ]);
    expect(found).toEqual(['p:rust-lint-tests', 'p:unit-run', 'p:chained']);
  });
});
