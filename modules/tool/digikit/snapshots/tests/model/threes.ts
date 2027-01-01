import { expect, test } from 'vitest';

import { buildModel } from './build.ts';

/**
 * All sequences of three operations of the model from one of its starts: the long part of the run in logic.hostc.test.ts. It is the module's integration test, so it
 * runs when the module or what it compiles changes. A file for each start, so that they can run beside each other.
 */
export function threes(start: number, from: string, parts: 'product' | 'small' = 'product'): void {
  test(`the model: all sequences of three operations keep the invariants, from ${from}`, () => {
    expect(buildModel(parts).run({ args: ['three', String(start)], timeoutMs: 180_000 }).status).toBe(0);
  }, 240_000);
}
