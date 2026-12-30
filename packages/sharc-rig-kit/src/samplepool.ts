/**
 * PCM planes and pool records for the machine rigs, written the way the runtime does: planes in free L2, then the record, with
 * `ready` last (port of tests/support/sample_pool.py). Used by machines that play a sample from the pool: their conformance setup
 * and their playback tests.
 */
import { DIAG, TYPE_CACHE, nw } from './context.ts';
import { PyRandom } from './prng.ts';

export const PLANE_L = nw(0x200f0000); // normal-word addresses of the test PCM planes (free L2)
export const PLANE_R = nw(0x200f8000);
export const TOKEN = 7;
/** Planes for samples too long for L2: external memory, where a device keeps its pool; each may hold 8 million frames. */
export const LONG_PLANE_L = 0x10000000;
export const LONG_PLANE_R = 0x10400000;

/** The normal-word windows a plane may lie in: L2 (1 MB) and external memory. Past a window a normal-word address is taken as a byte address, so words land
 * elsewhere than where the reader reads them. */
const WINDOWS: readonly [number, number][] = [
  [nw(0x20000000), nw(0x20100000)],
  [0x10000000, 0x18000000],
];

/** Throws unless the plane of `words` words at normal-word address `at` lies in one window and clear of the kit's own buffers. */
export function checkPlane(at: number, words: number): void {
  const end = at + words;
  const where = `a sample plane of ${words} words at normal-word address 0x${at.toString(16)}`;
  const long = 'put a long sample at LONG_PLANE_L and LONG_PLANE_R';
  if (!WINDOWS.some(([lo, hi]) => at >= lo && end <= hi))
    throw new Error(`${where} leaves its memory window (L2 or external); ${long}`);
  if (at < nw(DIAG + 0x1000) && end > nw(TYPE_CACHE)) throw new Error(`${where} overlaps the rig's buffers; ${long}`);
}

type Poke = (address: number, word: number) => void;

/** n int16 samples of noise from a fixed seed. */
export function noise(seed: number, n: number): number[] {
  const rng = new PyRandom(seed);
  return Array.from({ length: n }, () => rng.randRange(-32768, 32768));
}

/** Two int16 samples per word, the first in the low half; an odd tail is padded with zero. */
export function pack(plane: readonly number[]): number[] {
  const p = plane.map((v) => v & 0xffff);
  if (p.length % 2) p.push(0);
  const out: number[] = [];
  for (let i = 0; i < p.length; i += 2) out.push((p[i]! | (p[i + 1]! << 16)) >>> 0);
  return out;
}

/** Write the packed planes at the two plane addresses. */
export function writePlanes(
  poke: Poke,
  left: readonly number[],
  right: readonly number[],
  planeL = PLANE_L,
  planeR = PLANE_R,
): void {
  const planes = [
    [planeL, pack(left)],
    [planeR, pack(right)],
  ] as const;
  for (const [at, words] of planes) checkPlane(at, words.length);
  for (const [at, words] of planes) words.forEach((w, k) => poke(at + k, w));
}

/** Publish record `index` of the table at word address `base` (8 words per record). */
export function publish(
  poke: Poke,
  base: number,
  index: number,
  frames: number,
  srcRate: number,
  channels: number,
  token = TOKEN,
  planeL = PLANE_L,
  planeR = PLANE_R,
): void {
  const rec = base + 8 * index;
  const baseR = channels === 1 ? planeL : planeR;
  [0, token, frames, srcRate, channels, 1, planeL, baseR].forEach((w, k) => poke(rec + k, w));
  poke(rec, 1); // ready last
}
