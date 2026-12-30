import { expect, it } from 'vitest';
import { ScriptRun } from '../workbench/script-editor/script-run';
import { FakeClock } from './page-support/fake-device';

it('goes back to the pass that was asked for when a failing param value is left', async () => {
  // with the param at 0, pass 3 fails
  const run = new ScriptRun(new FakeClock(), () => 120, async () => ({
    load: () => null,
    run: ({ pass, params }) => (pass === 2 && params![0] === 0 ? { error: 'divide-by-zero' } : { steps: 'x...' }),
  }));
  await Promise.resolve();
  const use = (param: number) =>
    run.use({ bytes: new Uint8Array(), params: [] }, { length: 4, trigs: [true], params: [param] });
  use(1);
  run.choose(9);
  use(0);
  expect(run.number()).toBe(1);
  use(1);
  expect(run.number()).toBe(9);

  use(0);
  run.choose(-1);
  use(1);
  expect(run.number()).toBe(0);
});
