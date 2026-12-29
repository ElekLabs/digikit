import { describe, expect, it } from 'vitest';
import { refusal } from '../src/script-vm.ts';

describe('refusal', () => {
  it('never reads a number the interpreter does not have as success', () => {
    expect(refusal(0)).toBeNull();
    expect(() => refusal(-99)).toThrow('unknown error code -99');
  });
});
