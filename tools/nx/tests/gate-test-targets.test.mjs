import { describe, expect, it } from 'vitest';
import { gateTestTargets } from '../test-levels.mjs';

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
