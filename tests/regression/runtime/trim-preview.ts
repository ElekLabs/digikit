// The preview of the recorder's trim screen on the Digitakt II, as the screen shows it. Its cursor is the DSP's play position, which the firmware
// reads from header word 2 (byte +0x08) of the DSP's reply record, the word that also carries our playhead while a track is selected
// (docs/findings/257). The device tests that compare this screen of an image of ours with stock's share it.
import { MS } from '@digi/test-support';
import type { Session } from '@digi/test-support/device';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { expect } from 'vitest';

/** A stepped session driven by the panel: the guest takes input while the emulator steps. */
export const wait = (session: Session, ms: number) => session.client.step(ms * MS);
export async function tap(session: Session, key: string, ms = 500) {
  await session.client.inputTap(session.key(key), 50 * MS);
  await wait(session, ms);
}
export async function hold(session: Session, key: string, down: boolean, ms = 50) {
  await session.client.inputButton(session.key(key), down);
  await wait(session, ms);
}

/** Header word 2 (byte `+0x08`) of the reply record copy at `record`. The DSP stores it little-endian in halfwords: the halves are swapped for a ColdFire long. */
export async function playheadWord(session: Session, record: number): Promise<number> {
  const raw = (await session.client.call<{ value: number }>('mem.cf.peek', { addr: record + 8 })).value >>> 0;
  return ((raw << 16) | (raw >>> 16)) >>> 0;
}

export interface TrimPreview {
  /** The trim screen before the preview: the waveform of the recording and its times. */
  screen: boolean[][];
  /** The playhead word that the ColdFire reads on that screen. */
  word: number;
  /** The column of the preview's cursor at three moments. */
  cursor: number[];
  /** The playhead word when the preview has stopped: where it ended, which stock keeps and shows again on the next trim screen. */
  end: number;
}

/** The columns of a screen that differ from `quiet`, in the plot of the trim screen: the preview's cursor and nothing else. */
const cursorColumns = (screen: boolean[][], quiet: boolean[][]): number[] =>
  Array.from({ length: screen[0]!.length }, (_, x) => x).filter(
    (x) => screen.slice(12, 52).filter((row, y) => row[x] !== quiet[12 + y]![x]).length > 20,
  );

/**
 * Records with the recorder, plays the recording in the trim screen and reads where the cursor is at three moments: one column per moment, which is
 * what shows the DSP's play position. The same keys give the same columns, within the few columns that the emulator's key timing moves them; a position
 * that is not the DSP's stays put or jumps by tens of columns. The session is stepped, and `record` is the address of the reply record copy. It
 * discards the recording and leaves the recorder. `settleMs` passes between opening the recorder and starting to record: a note that sounds then ends
 * first, so that the recording is of the same silence as another run's.
 */
export async function trimPreview(session: Session, record: number, settleMs = 0): Promise<TrimPreview> {
  await tap(session, 'SAMPLING', 600);
  await wait(session, settleMs);
  await tap(session, 'YES', 100);
  await wait(session, 1200);
  await tap(session, 'YES', 2000);
  const screen = await grid(session);
  const word = await playheadWord(session, record);
  await hold(session, 'FUNC', true, 20);
  await hold(session, 'YES', true, 10);
  const cursor: number[] = [];
  for (let i = 0; i < 3; i++) {
    await wait(session, i === 0 ? 150 : 250);
    cursor.push(cursorColumns(await grid(session), screen).at(-1) ?? 0);
  }
  await hold(session, 'YES', false);
  await hold(session, 'FUNC', false, 300);
  const end = await playheadWord(session, record);
  await hold(session, 'FUNC', true, 100);
  await tap(session, 'NO', 800);
  await hold(session, 'FUNC', false, 300);
  await tap(session, 'NO', 800);
  return { screen, word, cursor, end };
}

/** Columns the cursor may differ by: one column is about 10 ms of the recording, and the cursor moves about 24 columns between two moments. */
const CURSOR_SLACK = 5;

export function expectCursorAsStock(ours: number[], stock: number[]) {
  expect(stock[2]! - stock[0]!, "stock's cursor moves").toBeGreaterThan(10);
  ours.forEach((column, i) =>
    expect(
      Math.abs(column - stock[i]!),
      `cursor at moment ${i}: ${ours.join()} against stock's ${stock.join()}`,
    ).toBeLessThanOrEqual(CURSOR_SLACK),
  );
}
