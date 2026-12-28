import fs from 'node:fs';
import path from 'node:path';
import { waitClock } from '@digi/test-support';
import { expect, test } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { captureNote } from '@digi/regression/runtime/note-capture.ts';
import { frames, runFrames } from '@digi/regression/runtime/dsp-state.ts';
import { pickSine } from '@digi/regression/runtime/panel-waits.ts';
import { peakWithin } from '@digi/signal';
import { readFloatWav } from '@digi/regression/runtime/pcm-files.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { packModuleVariant, SINE_OCTAVE_UP } from '@digi/regression/runtime/module-variant.ts';
import { sendCc, sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';

/**
 * What a user hears when a machine is reloaded with a note held (docs/plans/extension-model.md E5): the old build, silence, then the new build. `RELOAD` swaps the code, the DSP part and
 * the keys of a loaded module without a boot. The two builds of `test/sine` have the same module id and keys and differ in one constant (`packModuleVariant`: the DSP phase increment, one
 * octave), so a reload that kept the old DSP image plays the old pitch.
 *
 * This is the one case that needs the real DSP; one capture shows all of it, and it ends when the new note has sounded long enough. What a reload leaves behind, a series of reloads and a project
 * that uses the machine are reload-bookkeeping.device.test.ts on link. That the DSP renders silence for the placeholder row is a rig test (`runtime/platform/dsp-voice/tests`).
 */
const MIDI_CHANNEL = 1;
/**
 * The AMP envelope CCs of the track (MIDI appendix of each manual: Digitakt II B.5, Digitone II C.5): HOLD and DECAY. HOLD = 127 is NOTE: the hold phase lasts as long as the key
 * is held (the default hold ends by itself and the note faded out in the middle of the measured span), the decay then only shapes the release after the note off.
 */
const AMP_CC = { dt2: { hold: 80, decay: 81 }, dn2: { hold: 85, decay: 86 } } as const;
/**
 * The track's FX send CCs (Digitakt II B.7, Digitone II C.7): delay, reverb, chorus. They are set to 0 so that the capture holds the voice only: the default Digitone II sound sends
 * to the effects, and their tail after the voice is cut (a decorrelated 220 Hz at about -30 dB, left and right unlike) is no leak of the placeholder.
 */
const SEND_CC = { dt2: [84, 85, 12], dn2: [30, 31, 29] } as const;
const NOTE = 57; // A3: 220 Hz, and 440 Hz in the build an octave up
const HZ = { before: 220, after: 440 } as const;
/** Interleaved stereo samples of a block: 48 kHz at 1500 blocks a second. */
const PER_BLOCK = (2 * 48_000) / 1500;
/** Blocks after the swap that are skipped (the attack of the new note), and blocks that its level and pitch are read over. */
const SETTLE_BLOCKS = 150;
const READ_BLOCKS = 400;
const WINDOWS = 32;

/** Upward zero crossings of the left channel (every second sample of the interleaved stereo PCM) of `xs[from..to)`: the frequency between the first and the last. */
function leftHz(xs: Float32Array, from: number, to: number, rate = 48_000): number {
  const at: number[] = [];
  let prev = xs[from]!;
  for (let i = from + 2; i < to; i += 2) {
    if (prev < 0 && xs[i]! >= 0) at.push((i - from) / 2);
    prev = xs[i]!;
  }
  if (at.length < 3) throw new Error(`fewer than two periods in ${(to - from) / 2} samples`);
  return (rate * (at.length - 1)) / (at.at(-1)! - at[0]!);
}

cardRigs(
  'the sound of a machine reload',
  {
    dsp: 'sharc',
    roots: RT,
    symbols: CARD_SYMBOLS,
    startEmpty: true, // the first boot is the one with the machine on the card
    initial: ({ mod }) => ({ modules: ['test/sine'], selection: [mod('test/sine').name] }),
    uploads: true,
    relaxFs: true,
  },
  (h) => {
    test('a held note is silent inside the swap, and the next note has the pitch of the build just loaded', async () => {
      expect(await bootInfoLoaded(h.session, h.plan), 'the machine is loaded').toMatchObject({ safe: 0, loaded: 1 });
      const rt = await h.first();
      const device = rt.session.options.device as 'dt2' | 'dn2';
      const modulePath = moduleStorePath(device, 'test/sine');
      const artifacts = liveArtifacts(rt.session, 'reload-sound');
      const sine = async () => (await h.usb(rt, (dk) => dk.modules())).find((m) => m.name === 'test/sine')!;
      const before = await sine();
      const octave = await packModuleVariant({ moduleDir: 'tests/fixtures/modules/sine', id: 'test/sine', device, edits: [SINE_OCTAVE_UP], out: path.join(artifacts, 'sine-octave.dkm') });
      await h.usb(rt, (dk) => dk.put(modulePath, fs.readFileSync(octave)));

      await pickSine(rt);
      await sendCc(rt, MIDI_CHANNEL, AMP_CC[device].hold, 127); // the note sounds as long as the key is held, so its end is no fade
      await sendCc(rt, MIDI_CHANNEL, AMP_CC[device].decay, 64);
      for (const cc of SEND_CC[device]) await sendCc(rt, MIDI_CHANNEL, cc, 0); // the voice only: no effect tail in the swap

      const file = path.join(artifacts, 'swap.wav');
      const trigger = (await frames(rt.session)) + 300;
      const mark = { start: 0, end: 0 };
      await captureNote(rt.session, {
        file,
        trigger,
        tag: 'reload swap',
        length: 0, // `during` runs on as far as the checks read
        noPress: true,
        during: async () => {
          await sendNote(rt, MIDI_CHANNEL, NOTE, 100);
          await waitClock(rt.clock, 400); // the note sounds for 400 emulated ms before the reload starts
          mark.start = (await frames(rt.session)) - trigger;
          const end = await h.usb(rt, (dk) => dk.reloadAndWait(modulePath));
          mark.end = (await frames(rt.session)) - trigger;
          expect(end, 'the reload of the machine').toEqual({ result: 0, unloaded: true });
          // the held note belonged to the old build: a new note after the swap is the proof that the new row plays
          await sendNoteOff(rt, MIDI_CHANNEL, NOTE);
          await sendNote(rt, MIDI_CHANNEL, NOTE, 100);
          await runFrames(rt.session, SETTLE_BLOCKS + READ_BLOCKS);
        },
      });

      const pcm = readFloatWav(file);
      const at = (block: number) => Math.floor(block * PER_BLOCK) & ~1;
      const from = mark.end + SETTLE_BLOCKS;
      expect(pcm.length, `the recording holds ${READ_BLOCKS} blocks of the new note (the swap was ${mark.start}..${mark.end})`).toBeGreaterThanOrEqual(at(from + READ_BLOCKS));
      const step = Math.floor((mark.end - mark.start) / WINDOWS);
      const swap = Array.from({ length: WINDOWS }, (_, i) => peakWithin(pcm, at(mark.start + i * step), at(mark.start + (i + 1) * step)));
      const heard = {
        swap: mark,
        before: { peak: peakWithin(pcm, at(mark.start - 200), at(mark.start)), hz: leftHz(pcm, at(mark.start - 200), at(mark.start)) },
        windows: swap,
        after: { peak: peakWithin(pcm, at(from), at(from + READ_BLOCKS)), hz: leftHz(pcm, at(from), at(from + READ_BLOCKS)) },
      };
      record(artifacts, 'reload-sound', heard);
      console.info(`reload-sound ${device} ${JSON.stringify(heard)}`);
      expect(heard.before.peak, 'the held note is audible before the reload').toBeGreaterThan(0.01);
      expect(Math.abs(heard.before.hz / HZ.before - 1), `the old build plays ${HZ.before} Hz (${heard.before.hz.toFixed(1)})`).toBeLessThan(0.02);
      // a run of quiet windows inside the swap, not one dip: at least 3 in a row below 1% of the level before
      const quiet = swap.map((p) => (p < heard.before.peak * 0.01 ? 'q' : '.')).join('');
      expect(quiet, `silence inside the swap: peaks ${swap.map((p) => p.toFixed(4)).join(' ')} against ${heard.before.peak.toFixed(4)} before`).toContain('qqq');
      expect(heard.after.peak, 'the new build is audible').toBeGreaterThan(heard.before.peak * 0.1);
      expect(Math.abs(heard.after.hz / HZ.after - 1), `the build just loaded plays ${HZ.after} Hz (${heard.after.hz.toFixed(1)})`).toBeLessThan(0.02);
      const after = await sine();
      expect({ types: after.types, rows: after.rows, faults: after.faults }, 'the machine type and the voice row are the ones it had, and the guard counted no fault').toEqual({ types: before.types, rows: before.rows, faults: 0 });
    });
  },
);
