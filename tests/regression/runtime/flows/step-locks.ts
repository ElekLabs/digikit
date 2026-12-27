import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { panelKeys } from './panel-keys.ts';

/** Live recording on: REC held, PLAY. */
export const startRecording = async (rt: TestRuntime) => {
  const rec = rt.session.key('REC');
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
    const key = rt.session.key(`TRIG ${step}`);
    await rt.session.client.inputButton(key, true);
    await panelKeys(rt).settle(200);
    if ((await frame()) !== plain) locked.push(step);
    await rt.session.client.inputButton(key, false);
    await panelKeys(rt).settle(200);
  }
  return locked;
};
