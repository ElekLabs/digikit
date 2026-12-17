import { describeOn } from '@digi/regression/runtime/devices.ts';
import fs from 'node:fs';
import path from 'node:path';
import { oledPng, repoRoot, scheduledTurns } from '@digi/test-support';
import { expect, test } from 'vitest';
import { WAVE_ENCODER, enc, onScreen, overlayOn, pageToOn, secondPageRig, settledOn, sourceView, SHOT_TRACK } from './second-page-rig.ts';

// The Syntakt keeps a sample's PCM in the peer's memory, so the detailed wave page reads the entry's card file in the worker task (docs/plans/syntakt-pages.md, "Waveform page").
// The sample: silent for the first 150 frames, then a loud square wave. 150 frames are less than one overview bin (a bin is about 260 frames), so the overview shows every bin
// loud, the silent start included; only the windows of a zoom can show the silence, as a run of flat columns after the START marker. The device fact: the zoomed plot is the file's own
// columns, not the stretched overview.

const GAP = 150;
const FRAMES = 3 * 44100;

function gapWav(): Uint8Array {
  const pcm = Buffer.alloc(FRAMES * 2);
  for (let i = GAP; i < FRAMES; i++) pcm.writeInt16LE(Math.floor(i / 8) % 2 === 0 ? 20000 : -20000, i * 2);
  const h = Buffer.alloc(44);
  h.write('RIFF', 0);
  h.writeUInt32LE(36 + pcm.length, 4);
  h.write('WAVEfmt ', 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(44100, 24);
  h.writeUInt32LE(88200, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write('data', 36);
  h.writeUInt32LE(pcm.length, 40);
  return Uint8Array.from(Buffer.concat([h, pcm]));
}

/** The plot's columns: right of its axis (column 17, lit, the left bound of a silent run) and left of the END marker's line; the TRK box and labels around it are no part of the wave. */
const PLOT = { from: 18, to: 110 } as const;

/** Which plot columns have lit pixels well above the centre line (the row with most lit pixels). */
const loudColumns = (screen: boolean[][]) => {
  const lit = (y: number) => screen[y]!.filter(Boolean).length;
  let centre = 0;
  // the centre line is the fullest row of the plot area (the title bar above it is fuller still)
  for (let y = 20; y < 44; y++) if (lit(y) > lit(centre) || centre === 0) centre = y;
  return screen[0]!.map((_, x) => x >= PLOT.from - 1 && x < PLOT.to && screen.slice(Math.max(0, centre - 14), centre - 3).some((row) => row[x]));
};

/** The longest run of flat columns with loud columns on both sides, and whether every column after it is loud. */
const flatRun = (loud: boolean[]) => {
  // a plot that shows no wave yet (loading, window pending) has no loud columns to bound a run
  if (loud.filter(Boolean).length < 40) return { start: -1, length: 0, solidAfter: false };
  let best = { start: -1, length: 0, solidAfter: false };
  let x = 0;
  while (x < loud.length) {
    if (loud[x]) {
      x++;
      continue;
    }
    const start = x;
    while (x < loud.length && !loud[x]) x++;
    if (start > 0 && x < loud.length && x - start > best.length) {
      const end = loud.lastIndexOf(true);
      best = { start, length: x - start, solidAfter: loud.slice(x, end + 1).every(Boolean) };
    }
  }
  return best;
};

describeOn('st', 'SHOT wave page detail on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT wave detail', gapWav());

  test('zoomed in, the plot shows the silent start the overview cannot', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base, events }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlayOn, 'TRIG shows the SRC page of SHOT'));
      const view = await sourceView(rt, base.object);
      await pageToOn(rt, view, 1);
      const frames = path.join(repoRoot(), 'out/wave-detail');
      fs.mkdirSync(frames, { recursive: true });
      const whole = await settledOn(rt, (s) => loudColumns(s).filter(Boolean).length >= 60, 'the overview is drawn: the loaded sample fills the plot').catch(async (e: unknown) => {
        fs.writeFileSync(path.join(frames, 'overview.png'), oledPng(await rt.session.frameBytes()));
        // a job that failed says why in the log (PEAK_JOB: kind, status, entry, columns)
        const failed = await events.until('PEAK_JOB', () => true, { withinMs: 1500 }).catch(() => undefined);
        throw failed ? new Error(`a peak job failed: args ${JSON.stringify(failed.args)}`) : e;
      });
      fs.writeFileSync(path.join(frames, 'overview.png'), oledPng(await rt.session.frameBytes()));
      // the START marker and the first bin leave at most a column or two flat; the 150 silent frames are far less than one bin
      expect(flatRun(loudColumns(whole)).length, 'the overview shows no silent run: every bin holds loud frames').toBeLessThan(3);
      const turns = scheduledTurns(rt.session, rt.clock);
      let run = { start: -1, length: 0, solidAfter: false };
      let seen = { start: -1, length: 0, solidAfter: false };
      for (let i = 0; i < 40 && seen.length < 3; i++) {
        await turns.burst(enc(WAVE_ENCODER.zoom), 1, 4);
        // the window of the new zoom comes from a card read: judge the frame when it holds still, or the loop runs past the depth that shows the silence (all of it silent)
        let before: boolean[][] | undefined;
        seen = flatRun(
          loudColumns(
            await settledOn(
              rt,
              (s) => {
                const held = before !== undefined && s.every((row, y) => row.every((v, x) => v === before![y]![x]));
                before = s;
                return held;
              },
              'the frame holds still after a zoom',
            ),
          ),
        );
      }
      try {
        const zoomed = await settledOn(rt, (s) => flatRun(loudColumns(s)).length >= 3, 'the zoomed plot shows a flat run at the START marker');
        run = flatRun(loudColumns(zoomed));
      } finally {
        fs.writeFileSync(path.join(frames, 'zoomed.png'), oledPng(await rt.session.frameBytes()));
      }
      expect(run.solidAfter, 'every column after the silence is the loud square wave').toBe(true);
      await pageToOn(rt, view, 0); // the tests share one session
    });
  });
});
