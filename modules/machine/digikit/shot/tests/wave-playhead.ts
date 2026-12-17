import fs from 'node:fs';
import path from 'node:path';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { expect } from 'vitest';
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

/** The plot columns of `screen` that differ from `quiet`, left to right: the playhead (a 1 px inverted line) and nothing else. */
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

/**
 * The plot column of the active marker's solid line, or undefined: a column lit over most of the plot's height (the flag and the rail take a few rows) with a clear halo on both sides, which a
 * waveform does not have (the dotted marker of the other end is lit over about half the height).
 */
const MARKER_ROWS = 24;
const HALO_ROWS = 6;
export function markerColumn(screen: boolean[][]): number | undefined {
  const rows = screen.slice(PLOT.y, PLOT.y + PLOT.h);
  const lit = (x: number) => (x < 0 || x >= PLOT.w ? 0 : rows.filter((row) => row[PLOT.x + x]).length);
  const found: number[] = [];
  for (let x = 0; x < PLOT.w; x++) if (lit(x) >= MARKER_ROWS && lit(x - 1) <= HALO_ROWS && lit(x + 1) <= HALO_ROWS) found.push(x);
  return found.length === 1 ? found[0] : undefined;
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

/** The plot at rest: it shows the waveform and three readings in a row agree. */
async function restingPlot(session: Session): Promise<boolean[][]> {
  const read = () => grid(session);
  const same = (a: boolean[][], b: boolean[][]) => changedColumns(a, b).length === 0;
  let previous: boolean[][] | undefined;
  let agreeing = 0;
  // the waveform, not the zero line that the page draws until its peaks have arrived (the Syntakt's arrive about a second after the page: the overview is counted on the I/O task)
  const drawn = (s: boolean[][]) => s.slice(PLOT.y, PLOT.y + PLOT.h).filter((row) => row[PLOT.x + 40]).length >= 5;
  return pollEmulated(session, read, (s) => {
    agreeing = previous !== undefined && drawn(s) && same(s, previous) ? agreeing + 1 : 0;
    previous = s;
    return agreeing >= 3;
  }, { emulatedMs: 20_000, intervalMs: 300, message: 'the wave page shows its plot and holds still before the note' });
}

async function observePlayhead(
  session: Session,
  { trig, again, frames, name }: { trig: (until: Until) => Promise<unknown>; again?: (until: Until) => Promise<unknown>; frames: string; name: string },
) {
  const read = () => grid(session);
  const same = (a: boolean[][], b: boolean[][]) => changedColumns(a, b).length === 0;
  const quiet = await restingPlot(session);
  await trig({ state: read, done: (s) => changedColumns(s, quiet).length >= 1, what: 'the playhead line shows while the note sounds', withinMs: 3000 });
  const first = await pollEmulated(session, read, (s) => changedColumns(s, quiet).length >= 1, {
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

/**
 * A looping note on the wave page, over a screen the caller has brought to the wave page with PLAY on a loop mode: the line shows while the note sounds, still moves in the tail after the
 * key went up (`trig` is a short press: its key-up releases the AMP envelope), and is gone once the tail has faded out. A looping voice never returns DK_DONE, so only the voice host's rule
 * (it ends the voice when the stock amp has released and faded, docs/findings/215) takes the line away. The waits are the screen's: the line's column and its absence.
 */
export async function expectLoopFadesOut(
  session: Session,
  { trig, frames, name }: { trig: (until: Until) => Promise<unknown>; frames: string; name: string },
) {
  const read = () => grid(session);
  const quiet = await restingPlot(session);
  await trig({ state: read, done: (s) => changedColumns(s, quiet).length >= 1, what: 'the line shows while the looped note sounds', withinMs: 3000 });
  const first = await pollEmulated(session, read, (s) => changedColumns(s, quiet).length >= 1, { emulatedMs: 3000, intervalMs: 50, message: 'the line shows while the looped note sounds' });
  const x1 = changedColumns(first, quiet)[0]!;
  // the key is up already: the tail is the sound, and the line moves through it
  const moved = await pollEmulated(session, read, (s) => {
    const c = changedColumns(s, quiet)[0];
    return c !== undefined && Math.abs(c - x1) > 2;
  }, { emulatedMs: 3000, intervalMs: 50, message: () => `the line moves from column ${x1} while the tail sounds` });
  fs.mkdirSync(frames, { recursive: true });
  fs.writeFileSync(path.join(frames, `${name}-tail.png`), await session.framePng());
  expect(changedColumns(moved, quiet).length, 'the tail still shows the line').toBeGreaterThanOrEqual(1);
  await pollEmulated(session, read, (s) => changedColumns(s, quiet).length === 0, {
    emulatedMs: 30_000,
    intervalMs: 200,
    message: 'the line is gone after the release has faded out (a looping voice never ends by itself)',
  });
}

/** The emulated time the line is watched for while the voice plays another slot than the page shows: two passes of a 16 step pattern at 120 bpm. */
const ABSENT_MS = 4500;

/**
 * The line is drawn exactly when the slot the page shows is the slot that sounds. A step whose SMP is locked to the second entry plays that entry at every pass; what the page shows meanwhile is
 * the firmware's (the base word, or the locked value while the step plays), so the test reads the word the page reads (`shown`) before and after each screen and holds the rule against it: a line
 * with the entry 0 shown before, after and a reading earlier is wrong, and the plot must be seen still with entry 0 shown. Then `show` brings the page to entry 1 and the line must come.
 * `play` starts the sequencer, `stop` stops it. The page is on the wave page when this is called and the step is locked already.
 */
export async function expectLineOnlyForTheSlotPlayed(
  session: Session,
  { play, shown, show, stop, frames, name }: { play: () => Promise<unknown>; shown: () => Promise<number>; show: () => Promise<unknown>; stop: () => Promise<unknown>; frames: string; name: string },
) {
  const read = () => grid(session);
  const quiet = await restingPlot(session);
  await play();
  let before = 1;
  let stillWithEntry0 = 0;
  let readings = 0;
  // a reading every 250 emulated ms (the poll's own interval) for ABSENT_MS: the rule is held against each
  await pollEmulated(session, async () => {
    const first = await shown();
    const lines = changedColumns(await read(), quiet);
    const last = await shown();
    return { first, lines, last };
  }, ({ first, lines, last }) => {
    const entry0 = before === 0 && first === 0 && last === 0;
    before = last;
    if (entry0 && lines.length >= 1) throw new Error(`a line shows at column ${lines[0]} while the voice plays entry 1 and the page shows entry 0`);
    if (entry0) stillWithEntry0++;
    return ++readings >= ABSENT_MS / 250;
  }, { emulatedMs: ABSENT_MS * 4, intervalMs: 250, message: 'the locked step plays while the plot is watched' }).catch(async (e) => {
    fs.mkdirSync(frames, { recursive: true });
    fs.writeFileSync(path.join(frames, `${name}-locked-failed.png`), await session.framePng());
    throw e;
  });
  expect(stillWithEntry0, 'the page showed entry 0 with a still plot at least once while the locked step played').toBeGreaterThan(0);
  await show();
  // the line must come while the page shows entry 1 (read before and after the screen); with entry 0 shown it must not (the rule of the loop above holds here too)
  before = 1;
  await pollEmulated(session, async () => {
    const first = await shown();
    const lines = changedColumns(await read(), quiet);
    const last = await shown();
    return { first, lines, last };
  }, ({ first, lines, last }) => {
    if (before === 0 && first === 0 && last === 0 && lines.length >= 1) throw new Error(`a line shows at column ${lines[0]} while the page shows entry 0`);
    before = last;
    return lines.length >= 1 && first === 1 && last === 1;
  }, { emulatedMs: 8000, intervalMs: 100, message: 'the line shows while the page shows the slot the voice plays' }).catch(async (e) => {
    fs.mkdirSync(frames, { recursive: true });
    fs.writeFileSync(path.join(frames, `${name}-locked-failed.png`), await session.framePng());
    throw e;
  });
  fs.mkdirSync(frames, { recursive: true });
  fs.writeFileSync(path.join(frames, `${name}-locked.png`), await session.framePng());
  await stop();
  await pollEmulated(session, read, (s) => changedColumns(s, quiet).length === 0, {
    emulatedMs: (NOTE_SECONDS + 3) * 1000,
    intervalMs: 200,
    message: 'the line is gone after the sequencer stopped and the note ended',
  });
}

/** A tap of a mode key (RECORD, PLAY) that ends when the key's lamp changed: the lamps are the firmware's own state of the mode. */
export async function tapMode(
  rt: { session: { leds(): Promise<{ leds: string }> }; ui: { tap(key: string, options: { holdMs: number; until: { state: () => Promise<string>; done: (v: string) => boolean; what: string; withinMs: number } }): Promise<unknown> } },
  key: string,
) {
  const lamps = async () => (await rt.session.leds()).leds;
  const before = await lamps();
  await rt.ui.tap(key, { holdMs: 40, until: { state: lamps, done: (v) => v !== before, what: `the lamps show ${key} changed the mode`, withinMs: 5000 } });
}
