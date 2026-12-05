import path from 'node:path';
import { expect, test } from 'vitest';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { FIRMWARE, describeOn } from '@digi/regression/runtime/devices.ts';
import { dspBytes, dspWords } from '@digi/regression/runtime/dsp-state.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { readFloatWav } from '@digi/regression/runtime/pcm-files.ts';
import { dynType, selectDt2, trackType } from '@digi/regression/runtime/project-kit.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { expectLoaded, tableSymbols } from './machines-kit.ts';

/**
 * A run-time machine on core/voice-pool's shared voice pool (docs/plans/voice-pool.md section 9), DT2 1.17, image set `voice-pool`. Device test because
 * only the firmware shows it: the block interrupt's frame, the machines dispatch on the DSP and the sound. `test/sine` is on track 1; with VOICES 4 a
 * chord takes the home slot and two borrowed slots. Each slot gets track 1's machine type, the borrowed ones the pool's run-time words, the three notes
 * sound at their pitches, and the dispatch gives the machine the note's track as `dk_voice_in.track` (not the slot). When the notes have ended the
 * slots are their own tracks' again.
 */
const ID = 'test/sine';
const DSP_FRAME = 0x2558dc; // the DSP's copy of the block frame (halfwords little endian)
const IN_TRACK = 16; // dk_voice_in.track, a byte offset (DK_IN_TRACK, sdk/dsp/contract/dk_machine.inc)
const RATE = 48000;
const CHORD = [60, 64, 67];
const hz = (note: number) => 440 * 2 ** ((note - 69) / 12); // test/sine

/** Amplitude of the sine of `f` in x over [from, to) (Goertzel). */
function tone(x: Float32Array, f: number, from: number, to: number): number {
  const w = (2 * Math.PI * f) / RATE;
  let re = 0;
  let im = 0;
  for (let i = Math.max(0, from); i < Math.min(to, x.length); i++) {
    re += x[i]! * Math.cos(w * i);
    im -= x[i]! * Math.sin(w * i);
  }
  return (2 * Math.hypot(re, im)) / Math.max(1, Math.min(to, x.length) - from);
}

describeOn('dt2', `DT2 ${FIRMWARE.dt2} machines dispatch with core/voice-pool`, () => {
  const run = cardRig('dt2', 'pool-track-dt2', {
    dsp: 'sharc',
    roots: rootsOf('voice-pool'),
    symbols: [...tableSymbols('dt2'), '_dv_in', 'vp_voices', 'vp_owner', 'vp_log', 'vp_log_n'],
    initial: () => ({}),
  });

  test('a chord of a run-time machine on three slots: its type and track on each, the three tones, the slots home again', async () => {
    const rt = await run.load('with-sine', { modules: [ID], selection: [run.mod(ID).name] });
    const { session } = rt;
    await expectLoaded(rt, run);
    const type = await dynType(session, run.plan, ID, 'sine');
    await selectDt2(rt, 1, type, 7);
    expect(await trackType(session, 1), 'track 1 holds the type of Sine').toBe(type);

    const sym = (n: string) => planSymbol(run.plan, n);
    const cfBytes = async (name: string, n: number): Promise<number[]> => {
      const out: number[] = [];
      for (let i = 0; i < n; i += 4) {
        const w = (await session.client.memPeek(sym(name) + i))! >>> 0;
        out.push(w >>> 24, (w >>> 16) & 0xff, (w >>> 8) & 0xff, w & 0xff);
      }
      return out.slice(0, n);
    };
    /** The last `n` note starts of the pool's log: {slot, note}. */
    const starts = async (n: number) => {
      const count = (await session.client.memPeek(sym('vp_log_n')))! >>> 0;
      const raw = await cfBytes('vp_log', 32 * 8);
      return Array.from({ length: n }, (_, i) => (((count - n + i) % 32) + 32) % 32).map((e) => ({ slot: raw[e * 8 + 5]!, note: raw[e * 8 + 6]! }));
    };
    // VOICES 4 reserved on track 1 (core/voice-pool); tracks 14 to 16 DYN leave room (reservations stay within 16)
    await session.client.call('mem.cf.write', { addr: sym('vp_voices'), hex: Buffer.from([4, ...Array(12).fill(1), 0xff, 0xff, 0xff]).toString('hex') });

    const file = path.join(run.artifacts, 'chord.wav');
    await rpc(session, 'pcm.tap', { action: 'start' });
    await rpc(session, 'pcm.tap', { action: 'capture', path: file });
    const tracks: number[] = [];
    try {
      for (const n of CHORD) {
        await sendNote(rt, 1, n, 100);
        await rt.ui.wait({ ms: 4, why: 'the next MIDI note in another block' });
      }
      await rt.ui.wait({ ms: 300, why: 'the chord sounds' });
      // dk_voice_in of the voice the dispatch rendered last (core/dsp-voice's `_dv_in`): every sounding run-time voice is track 1's, so its track
      // is 0 at every read; without the pool's run-time words it is the slot of the last voice
      for (let i = 0; i < 8; i++) {
        tracks.push((await dspWords(session, sym('_dv_in') + IN_TRACK, 1))[0]!);
        await rt.ui.wait({ ms: 7, why: 'other blocks' });
      }
      await rt.ui.wait({ ms: 300, why: 'the chord sounds on' });
    } finally {
      await rpc(session, 'pcm.tap', { action: 'capture_stop' });
    }
    await rt.ui.wait({ ms: 50, why: 'the last samples reach the capture' });
    const placed = await starts(3);
    const frame = await dspBytes(session, DSP_FRAME, 0xda + 0x60 * 16);
    const slot = (k: number) => ({ type: frame.readUInt16LE(0x94 + 2 * k), h0: frame.readUInt16LE(0xda + 0x60 * k + 0x14) });
    const x = readFloatWav(file).filter((_, i) => i % 2 === 0); // the left channel
    const tones = CHORD.map((n) => {
      const [from, to] = [x.length - 0.3 * RATE, x.length];
      const side = Math.max(tone(x, hz(n) * 2 ** (1 / 24), from, to), tone(x, hz(n) * 2 ** (-1 / 24), from, to));
      return { n, on: tone(x, hz(n), from, to), side };
    });
    const why = JSON.stringify({ placed, slots: placed.map((l) => slot(l.slot)), tracks, tones });
    expect(placed.map((l) => l.note), `the three notes started: ${why}`).toEqual(CHORD);
    expect(new Set(placed.map((l) => l.slot)).size, `on three slots: ${why}`).toBe(3);
    expect(placed.some((l) => l.slot !== 0), `borrowed slots among them: ${why}`).toBe(true);
    for (const l of placed) {
      expect(slot(l.slot).type, `slot ${l.slot} has track 1's machine: ${why}`).toBe(type);
      // the run-time words: 0xD200 | the note's track << 4 on a borrowed slot
      if (l.slot !== 0) expect(slot(l.slot).h0, `slot ${l.slot} carries the note's track: ${why}`).toBe(0xd200);
    }
    expect(tracks, `the machine renders every note as track 1's: ${why}`).toEqual(Array(8).fill(0));
    for (const t of tones) expect(t.on, `note ${t.n} sounds at its pitch: ${why}`).toBeGreaterThan(3 * t.side + 1e-3);

    // the borrowed slots go back to their tracks when the notes have ended: the frame is the stock one again
    for (const n of CHORD) await sendNoteOff(rt, 1, n);
    const home = [...Array(16).keys()];
    let owner = await cfBytes('vp_owner', 16);
    for (let i = 0; i < 60 && owner.some((o, k) => o !== k); i++) {
      await rt.ui.wait({ ms: 250, why: 'the release tails end' });
      owner = await cfBytes('vp_owner', 16);
    }
    expect(owner, 'every slot is its own track again after the tails').toEqual(home);
    await session.client.call('mem.cf.write', { addr: sym('vp_voices'), hex: Buffer.from(Array(16).fill(1)).toString('hex') });
    await session.expectNoFault('a run-time machine on the voice pool');
  }, 900_000);
});
