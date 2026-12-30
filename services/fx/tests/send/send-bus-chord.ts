import path from 'node:path';
import { expect } from 'vitest';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { dspBytes, runToFrame, FXR } from '@digi/regression/runtime/dsp-state.ts';
import { captureNote, pausedTrigger } from '@digi/regression/runtime/note-capture.ts';
import { addedFactorOf, pcmStats } from '@digi/regression/runtime/pcm-files.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import type { Session } from '@digi/test-support/device';

// The voice slot bus side of the send route (a device whose port names the bus: `hasSlotBus`): a release-tail chord that sounds in two slots,
// and the capture with every slot free. send-pcm.device.test.ts runs `chordCase` on its send card.
// The two chord captures each start on a fresh baseline and at the same DSP frame: the two key presses of a chord land on the same frames
// only from the same state, and the dry and the full capture are compared sample for sample.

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

/** The session runs until every voice slot is free (its bus is silent): a capture that starts here holds no tail of an earlier note. */
export async function awaitFreeSlots(session: Session, slotBus: number): Promise<void> {
  await pollEmulated(
    session,
    () => slotPeaks(session, slotBus),
    (peaks) => peaks.every((peak) => peak === 0),
    { emulatedMs: 30_000, intervalMs: 100, message: 'every voice slot is free' },
  );
}

/** TRIG 1 goes down at the trigger, up at +60 and down again at +120; at +220 both notes sound, the first in its release. */
async function captureChord(session: Session, slotBus: number, trigger: number, artifacts: string, tag: string): Promise<string> {
  const file = path.join(artifacts, `${tag}.wav`);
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
  return file;
}

/** Write the four amount words of effect row 0 (its table starts at `rows`; a byte per track) and check that the row holds them. */
async function patchAmounts(session: Session, rows: number, words: number[], row: () => Promise<number[]>): Promise<void> {
  await rpc(session, 'run.mode', { mode: 'paused' });
  await rpc(session, 'dsp.patch', {
    text: words.map((word, i) => `DM ${(rows + 4 * (FXR.AMT0 + i)).toString(16)} ${word.toString(16).padStart(8, '0')}\n`).join(''),
  });
  expect((await row()).slice(FXR.AMT0, FXR.AMT0 + 4), 'amounts read back').toEqual(words);
}

export interface ChordCase {
  /** A fresh baseline of the send card with the sine selected on track 1. */
  boot: (tag: string) => Promise<Session>;
  /** Effect row 0 of the session that `boot` gave last. */
  row: () => Promise<number[]>;
  /** The address of the effect table. */
  rows: number;
  slotBus: number;
  trigger: number;
  artifacts: string;
}

/**
 * The send return of the full chord carries half the sum of the chord's slots; then, with every track at full and every voice slot free, the
 * capture is silent.
 */
export async function chordCase({ boot, row, rows, slotBus, trigger, artifacts }: ChordCase): Promise<void> {
  const chord = async (tag: string, amount: number) => {
    const session = await boot(tag);
    await awaitFreeSlots(session, slotBus);
    const words = [amount, 0, 0, 0];
    await patchAmounts(session, rows, words, row);
    const file = await captureChord(session, slotBus, trigger, artifacts, tag);
    expect((await row()).slice(FXR.AMT0, FXR.AMT0 + 4), 'the amounts held over the capture').toEqual(words);
    return { session, file };
  };
  const dry = await chord('chord-dry', 0);
  const full = await chord('chord-full', 0x7f);
  const factor = addedFactorOf(dry.file, full.file);
  record(artifacts, 'chord-added-factor', { added_factor: factor });
  expect(Math.abs(factor / 0.5 - 1), 'send return carries half the sum of the chord slots').toBeLessThan(0.001);

  const { session } = full;
  await rpc(session, 'run.mode', { mode: 'free' });
  await awaitFreeSlots(session, slotBus);
  const all = Array<number>(4).fill(0x7f7f7f7f);
  await patchAmounts(session, rows, all, row);
  const file = path.join(artifacts, 'idle.wav');
  await captureNote(session, {
    file,
    trigger: (await pausedTrigger(session)).trigger,
    tag: 'idle',
    length: 750,
    skipStep: true,
    noPress: true,
  });
  const after = await row();
  expect(after.slice(FXR.AMT0, FXR.AMT0 + 4), 'the amounts held over the capture').toEqual(all);
  // the silence is not that of a dead effect
  expect(after[FXR.WAS], 'the send effect ran').toBe(1);
  expect(after[FXR.DIS], 'the send effect is still on').toBe(0);
  expect(after[FXR.NFAULT], 'the send effect has no fault').toBe(0);
  const idle = pcmStats(file);
  record(artifacts, 'idle-pcm', idle);
  expect(idle.samples).toBeGreaterThan(1000);
  expect(idle.peak, 'free slots contribute no signal').toBe(0);
}
