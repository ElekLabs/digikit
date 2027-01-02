import { Session } from '@digi/test-support/device';
import {
  REPLY_BEAT_BYTE,
  REPLY_HEADER_BYTES,
  REPLY_ROW_BYTES,
  REPLY_ROWS,
  REPLY_WHO_BYTE,
} from '../../../packages/sharc-rig-kit/src/gen_reply.ts';

// The DSP's reply record as the ColdFire holds it, for the contract tests against stock (docs/findings/257).

export const RECORD_BYTES = REPLY_HEADER_BYTES + REPLY_ROWS * REPLY_ROW_BYTES + 32;
/** Where the trailer starts: the meters of the tracks, which stock moves whenever a track sounds. */
export const TRAILER = REPLY_HEADER_BYTES + REPLY_ROWS * REPLY_ROW_BYTES;
/** Bytes that stock and ours may differ in: word 0 (the DSP's block time) and the two header bytes of ours. */
export const OURS = (at: number): boolean => at < 4 || at === REPLY_BEAT_BYTE || at === REPLY_WHO_BYTE;
/** +0x16 is a level that the stock DSP measures (it is sent to USB): with sound it differs between two runs as the audio does. */
export const LEVEL = [22, 23];

export const peek = async (session: Session, addr: number): Promise<number> =>
  (await session.client.call<{ value: number }>('mem.cf.peek', { addr })).value >>> 0;

/** The ColdFire's copy of the last reply record, at `record`. */
export async function readRecord(session: Session, record: number): Promise<number[]> {
  const words = await Promise.all(Array.from({ length: RECORD_BYTES / 4 }, (_, k) => peek(session, record + 4 * k)));
  return words.flatMap((value) => [24, 16, 8, 0].map((s) => (value >>> s) & 0xff));
}

/** The trailer bytes that stock holds at zero in `stock` and ours does not in `ours`. With sound the other trailer bytes move with it (meters). */
export function trailerBytesWritten(ours: number[][], stock: number[][]): number[] {
  const zero = (taken: number[][], at: number) => taken.every((r) => r[at] === 0);
  return Array.from({ length: RECORD_BYTES - TRAILER }, (_, k) => TRAILER + k).filter(
    (at) => zero(stock, at) && !zero(ours, at),
  );
}

/** The records of `blocks` consecutive blocks of a paused session. */
export async function takeRecords(session: Session, record: number, blocks: number): Promise<number[][]> {
  const out: number[][] = [];
  for (let k = 0; k < blocks; k++) {
    const now = (await session.client.call<{ dsp_frames: number }>('status')).dsp_frames;
    await session.client.runUntil({ frames: now + 1 });
    out.push(await readRecord(session, record));
  }
  return out;
}
