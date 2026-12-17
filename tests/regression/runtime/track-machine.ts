import { trackSetup } from '@digi/dk-session';
import { expect } from 'vitest';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { dynamicRange } from './synth.ts';

/**
 * Put the machine of module `module` (its first machine type, from the module list) on track `track` (1 based) through the firmware's own kit commit, awaited on SETUP_DONE. State is set
 * directly here; a test that drives the machine chooser itself (the UI is its subject) uses `pickSine` of panel-waits.ts. Needs the debug module on the card and a daemon that answers
 * protocol calls (not a paused card rig).
 */
export async function setTrackMachine(
  rt: Pick<TestRuntime, 'dk' | 'clock' | 'listen' | 'session'>,
  track: number,
  module = 'test/sine',
): Promise<number> {
  const { dk, clock, session } = rt;
  const found = (await dk.modules()).find((m) => m.name === module);
  expect(found, `${module} is loaded`).toBeDefined();
  const type = found!.types[0];
  expect(type, `${module} has a machine type`).toBeDefined();
  const events = await rt.listen();
  const setup = trackSetup(dk, events, {
    ready: { clock, withinMs: 30_000 },
    runTime: { first: dynamicRange(session.options.device)[0], modules: () => dk.modules() },
  });
  await setup.setMachine(track - 1, type!);
  return type!;
}
