/**
 * Our words in the DSP's reply record, decoded from the record's DSP words as the ColdFire reads its bytes. The ColdFire's byte `b` is the DSP's byte
 * `b ^ 1`. Our words are the least significant bytes of some 24-bit samples of its rows: [dsp.reply] of sdk/decl (gen_reply.ts), docs/findings/257.
 */
import { REPLY_DIAG, REPLY_FIRST_BYTE, REPLY_ROW_BYTES, REPLY_SAMPLE_BYTES, REPLY_WORDS_PER_ROW } from './gen_reply.ts';

/** The ColdFire record byte that holds byte `i` (0 the lowest) of reply word `w`. */
export const replyByte = (w: number, i: number): number =>
  REPLY_FIRST_BYTE +
  REPLY_ROW_BYTES * Math.floor(w / REPLY_WORDS_PER_ROW) +
  REPLY_SAMPLE_BYTES * (4 * (w % REPLY_WORDS_PER_ROW) + i);

/** The ColdFire byte `at` of a record given as its DSP words. */
const byteAt = (record: readonly (number | null)[], at: number): number =>
  ((record[(at ^ 1) >> 2] ?? 0) >>> (8 * ((at ^ 1) & 3))) & 0xff;

/** Reply word `w` of a record given as its DSP words. */
export const replyWord = (record: readonly (number | null)[], w: number): number =>
  [0, 1, 2, 3].reduce((v, i) => (v | (byteAt(record, replyByte(w, i)) << (8 * i))) >>> 0, 0);

/** A reply word from the three DSP words it lies in (byte 3 of the first, byte 0 of the second, bytes 1 and 2 of the third). */
export const replyWordOfDsp = ([a, b, c]: readonly (number | null)[]): number =>
  (((a ?? 0) >>> 24) | (((b ?? 0) & 0xff) << 8) | ((((c ?? 0) >>> 8) & 0xffff) << 16)) >>> 0;

/** Diagnostic word `j` (`dl_diag`). */
export const diagWord = (record: readonly (number | null)[], j: number): number => replyWord(record, REPLY_DIAG + j);

/** The ColdFire byte offsets that differ between two records and hold none of the first `words` reply words. */
export function strayBytes(
  before: readonly (number | null)[],
  after: readonly (number | null)[],
  words: number,
): number[] {
  const ours = new Set<number>();
  for (let w = 0; w < words; w++) for (let i = 0; i < 4; i++) ours.add(replyByte(w, i));
  const out: number[] = [];
  for (let at = 0; at < 4 * after.length; at++)
    if (byteAt(before, at) !== byteAt(after, at) && !ours.has(at)) out.push(at);
  return out;
}
