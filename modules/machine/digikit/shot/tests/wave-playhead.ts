import fs from 'node:fs';
import path from 'node:path';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';

// What the playhead tests of the wave page share (dt2 and dn2: wave-playhead.device.test.ts, st: syntakt/wave-playhead.device.test.ts). The firmware shows what the page does with the voice's
// position (the page is drawn by the machines service over the firmware's view, the voice runs on the SHARC or the peer CPU), so the tests press a real TRIG and read the screen.

/** The wave page's plot on the screen: 95 columns by 31 rows from canvas row 6; the wide canvas starts at global x 17 and y 12 (below the title bar). */
export const PLOT = { x: 17, y: 18, w: 95, h: 31 } as const;
/** A sample of this many seconds (mono, 44.1 kHz, one tone) so a note lasts long enough to see the line move. */
export const NOTE_SECONDS = 3;

/** A WAV of `seconds` of a 440 Hz tone. */
export function toneWav(seconds: number): Uint8Array {
  const frames = Math.round(44100 * seconds);
  const pcm = Buffer.alloc(frames * 2);
  for (let i = 0; i < frames; i++) pcm.writeInt16LE(Math.round(12000 * Math.sin((2 * Math.PI * 440 * i) / 44100)), i * 2);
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

/** The plot columns of `screen` that differ from `quiet`, left to right: the playhead (a 2 px line with a clear halo) and nothing else. */
export function changedColumns(screen: boolean[][], quiet: boolean[][]): number[] {
  const out: number[] = [];
  for (let x = 0; x < PLOT.w; x++) {
    for (let y = 0; y < PLOT.h; y++) {
      if (screen[PLOT.y + y]![PLOT.x + x] !== quiet[PLOT.y + y]![PLOT.x + x]) {
        out.push(x);
        break;
      }
    }
  }
  return out;
}

/** The wait a press ends on: the result on the screen, not the input being taken. */
type Until = { state: () => Promise<boolean[][]>; done: (screen: boolean[][]) => boolean; what: string; withinMs: number };

type Session = Parameters<typeof grid>[0] & Parameters<typeof pollEmulated>[0] & { framePng(): Promise<Buffer> };

/**
 * The line's life on the wave page, over a screen the caller has brought to the wave page: before the trig the plot is still; after it the line shows, a later reading has it further right,
 * and after the note ends the plot is as it was. `trig` plays the note (a real TRIG press); with `again` a second trig, while the first still sounds, must send the line back to the newer note.
 * Saves the frame with the line (4x PNG) to `frames`/`name`.png.
 */
export async function expectPlayhead(
  session: Session,
  options: { trig: (until: Until) => Promise<unknown>; again?: (until: Until) => Promise<unknown>; frames: string; name: string },
) {
  try {
    await observePlayhead(session, options);
  } catch (e) {
    // the screen at the failure is the first thing to look at
    fs.mkdirSync(options.frames, { recursive: true });
    fs.writeFileSync(path.join(options.frames, `${options.name}-failed.png`), await session.framePng());
    throw e;
  }
}

async function observePlayhead(
  session: Session,
  { trig, again, frames, name }: { trig: (until: Until) => Promise<unknown>; again?: (until: Until) => Promise<unknown>; frames: string; name: string },
) {
  const read = () => grid(session);
  const same = (a: boolean[][], b: boolean[][]) => changedColumns(a, b).length === 0;
  // the plot is quiet when it shows the zero line or the waveform and three readings in a row agree (the peaks load in the first moments)
  let previous: boolean[][] | undefined;
  let agreeing = 0;
  const drawn = (s: boolean[][]) => s.slice(PLOT.y, PLOT.y + PLOT.h).some((row) => row[PLOT.x + 40]);
  const quiet = await pollEmulated(session, read, (s) => {
    agreeing = previous !== undefined && drawn(s) && same(s, previous) ? agreeing + 1 : 0;
    previous = s;
    return agreeing >= 3;
  }, { emulatedMs: 20_000, intervalMs: 300, message: 'the wave page shows its plot and holds still before the note' });
  await trig({ state: read, done: (s) => changedColumns(s, quiet).length >= 2, what: 'the playhead line shows while the note sounds', withinMs: 3000 });
  const first = await pollEmulated(session, read, (s) => changedColumns(s, quiet).length >= 2, {
    emulatedMs: 3000,
    intervalMs: 100,
    message: 'the playhead line shows while the note sounds',
  });
  const x1 = changedColumns(first, quiet)[0]!;
  fs.mkdirSync(frames, { recursive: true });
  fs.writeFileSync(path.join(frames, `${name}-first.png`), await session.framePng());
  const later = await pollEmulated(session, read, (s) => (changedColumns(s, quiet)[0] ?? -1) > x1 + 2, {
    emulatedMs: 3000,
    intervalMs: 100,
    message: () => `the playhead line moves later than column ${x1}`,
  });
  fs.mkdirSync(frames, { recursive: true });
  fs.writeFileSync(path.join(frames, `${name}.png`), await session.framePng());
  let at = changedColumns(later, quiet)[0]!;
  if (again) {
    await again({ state: read, done: (s) => (changedColumns(s, quiet)[0] ?? 999) < at - 2, what: 'the second note sends the line back to the newer note', withinMs: 3000 });
    const newer = await pollEmulated(session, read, (s) => {
      const c = changedColumns(s, quiet)[0];
      return c !== undefined && c < at - 2;
    }, { emulatedMs: 3000, intervalMs: 100, message: () => `a second note sends the line back from column ${at} to the newer note` });
    at = changedColumns(newer, quiet)[0]!;
  }
  await pollEmulated(session, read, (s) => same(s, quiet), {
    emulatedMs: (NOTE_SECONDS + 3) * 1000,
    intervalMs: 200,
    message: 'the line is gone after the note ends',
  });
}
