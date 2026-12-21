import { describe, expect, it } from 'vitest';
import { gateTestTargets } from '../test-levels.mjs';

describe('gateTestTargets', () => {
  const table = {
    a: { level: 'test' },
    b: { level: 'integration', gate: 'toolchain' },
    c: { level: 'e2e' },
    d: { level: 'unknown', gate: 'check' },
    e: { level: 'unknown' },
  };

  it('takes an entry with a level and no gate reason', () => {
    expect(gateTestTargets(table)).toEqual(['a', 'c']);
  });
});
