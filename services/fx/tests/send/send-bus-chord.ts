import path from 'node:path';
import { expect } from 'vitest';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { dspBytes, runToFrame } from '@digi/regression/runtime/dsp-state.ts';
import { captureNote, pausedTrigger } from '@digi/regression/runtime/note-capture.ts';
import { addedFactorOf, pcmStats } from '@digi/regression/runtime/pcm-files.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import type { Session } from '@digi/test-support/device';

// The voice slot bus side of the send route (a device whose port names the bus: `hasSlotBus`): a release-tail chord that sounds in two slots,
// and the capture with every slot free. send-pcm.device.test.ts runs both on the card it already loads.

/** The peak of each of the 16 voice slot buses at this moment. */
async function slotPeaks(session: Session, slotBus: number): Promise<number[]> {
  const bus = await dspBytes(session, slotBus, 16 * 256);
  return Array.from({ length: 16 }, (_, slot) => {
    let peak = 0;
    for (let sample = 0; sample < 64; sample++) {
      const value = bus.readFloatLE(slot * 256 + sample * 4);
      expect(Number.isFinite(value), 'voice bus sample is finite').toBe(true);
      peak = Math.max(peak, Math.abs(value));
    }
    return peak;
  });
}

/** TRIG 1 goes down at the trigger, up at +60 and down again at +120; at +220 both notes sound, the first in its release. */
export async function captureChord(session: Session, slotBus: number, artifacts: string, tag: string): Promise<string> {
  const file = path.join(artifacts, `${tag}.wav`);
  const { trigger } = await pausedTrigger(session);
  const press = (down: boolean) => session.client.inputButton(session.key('TRIG 1'), down);
  await captureNote(session, {
    file,
    trigger,
    tag,
    during: async () => {
      await runToFrame(session, trigger + 60);
      await press(false);
      await runToFrame(session, trigger + 120);
      await press(true);
      await runToFrame(session, trigger + 220);
      const peaks = await slotPeaks(session, slotBus);
      const sounding = peaks.filter((peak) => peak > 1e-5).length;
      record(artifacts, `${tag}-voice-slots`, { peaks, sounding });
      expect(sounding, 'two notes of track 1 sound in at least two voice slots').toBeGreaterThanOrEqual(2);
    },
  });
  await rpc(session, 'run.mode', { mode: 'free' });
  return file;
}

/** The send return of the full chord carries half the sum of the chord's slots. */
export async function expectHalfOfChord(dry: string, full: string, artifacts: string): Promise<void> {
  const factor = addedFactorOf(dry, full);
  record(artifacts, 'chord-added-factor', { added_factor: factor });
  expect(Math.abs(factor / 0.5 - 1), 'send return carries half the sum of the chord slots').toBeLessThan(0.001);
}

/**
 * Every track sends at full (the amounts of effect row 0, `rows` is the first word of the effect table, `row` reads that row) and every voice slot is free:
 * the capture is silent.
 */
export async function idleCase(
  session: Session,
  slotBus: number,
  row: () => Promise<number[]>,
  rows: number,
  artifacts: string,
): Promise<void> {
  await pollEmulated(
    session,
    () => slotPeaks(session, slotBus),
    (peaks) => peaks.every((peak) => peak === 0),
    { emulatedMs: 30_000, intervalMs: 100, message: 'every voice slot is free' },
  );
  await rpc(session, 'run.mode', { mode: 'paused' });
  const all = Array<number>(4).fill(0x7f7f7f7f);
  await rpc(session, 'dsp.patch', {
    text: all.map((word, i) => `DM ${(rows + 4 * (19 + i)).toString(16)} ${word.toString(16)}\n`).join(''),
  });
  expect((await row()).slice(19, 23), 'amounts read back').toEqual(all);
  const file = path.join(artifacts, 'idle.wav');
  const { trigger } = await pausedTrigger(session);
  await captureNote(session, { file, trigger, tag: 'idle', length: 750, skipStep: true, noPress: true });
  expect((await row()).slice(19, 23), 'the amounts held over the capture').toEqual(all);
  const idle = pcmStats(file);
  record(artifacts, 'idle-pcm', idle);
  expect(idle.samples).toBeGreaterThan(1000);
  expect(idle.peak, 'free slots contribute no signal').toBe(0);
}
