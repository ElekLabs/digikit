import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { panelKeys } from './panel-keys.ts';

/** Live recording on: RECORD held, PLAY. */
export const startRecording = async (rt: TestRuntime) => {
  const rec = rt.session.key('RECORD');
  await rt.session.client.inputButton(rec, true);
  await panelKeys(rt).tap('PLAY');
  await rt.session.client.inputButton(rec, false);
};

/** The steps that show another machine page while their TRIG is held than the page shows: the steps with a lock. */
export const lockedSteps = async (rt: TestRuntime) => {
  const frame = async () => (await rt.session.client.framebufferGet({ hash: true })).sha256;
  const plain = await frame();
  const locked: number[] = [];
  for (let step = 1; step <= 16; step++) {
    await panelKeys(rt).hold(`TRIG ${step}`, true);
    if ((await frame()) !== plain) locked.push(step);
    await panelKeys(rt).hold(`TRIG ${step}`, false);
  }
  return locked;
};
