import { deviceKeys, Input } from '@digi/test-support';
import { expect } from 'vitest';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import {
  captureRemoteOled,
  prepareRemote,
  withRemoteRelease,
} from '@digi/regression/runtime/remote.ts';
import { openDigikitRow, openRuntimeAbout } from '@digi/regression/runtime/flows/menu.ts';

/** KEY navigation opens semantic ABOUT content; TURN reports accepted signed deltas. */
async function expectRemoteKeys(runtime: TestRuntime): Promise<void> {
  const { session, dk } = runtime;
  await withRemoteRelease(dk, runtime.clock, async () => {
    const plan = await prepareRemote(runtime);
    let shots = 0;
    const shot = (name: string) => captureRemoteOled(session, `${String(++shots).padStart(2, '0')}-${name}`);
    // every key is a remote KEY request; the OLED capture follows each (the captures stay an artifact, not a wait)
    const ui = runtime.ui.with(Input.remote(dk, runtime.clock, deviceKeys(session.options.device)));
    const rt = { ...runtime, ui };
    await shot('start');
    const o = { holdMs: 300 };
    await openDigikitRow(rt, 'ABOUT', { ...o, checkpoint: async (name) => void (await shot(name)) });
    await openRuntimeAbout(rt, plan, liveArtifacts(session, 'remote-input'), o);
    for (let i = 0; i < 4; i++) await ui.tap('NO', { holdMs: 300, until: { ms: 2000, why: 'remote keys do not pass the input queue' } });
    await shot('after-back');
    try {
      expect(await dk.remoteTurnOnce(1, 20)).toBe(20);
      expect(await dk.remoteTurnOnce(1, -20)).toBe(-20);
    } finally {
      await shot('turn-signed');
    }
  });
  await session.expectNoFault('remote keys');
}

runtimeTests('remote keys open ABOUT and TURN accepts signed deltas', expectRemoteKeys);
