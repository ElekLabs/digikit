import { expect, test } from 'vitest';

import { buildModel } from './model/build.ts';

// All sequences of three operations of the model, from each start: the long part of the run in logic.hostc.test.ts. It takes the minutes of a module's integration
// test, so it runs when the module or what it compiles changes. Each start is a test of its own.
for (const [start, from] of ['nothing on', 'a snapshot on', 'MORPH on'].entries()) {
  test(`the model: all sequences of three operations keep the invariants, from ${from}`, () => {
    expect(buildModel().run({ args: ['three', String(start)], timeoutMs: 180_000 }).status).toBe(0);
  }, 240_000);
}
