/**
 * The bank of bandpass bands on the SHARC-only rig: `_dk_rbank` (filter/rbank.inc), `_dk_rbank_coefs` (filter/rbank_coefs.inc)
 * and `_dk_svf_level` (filter/svf_level.inc), against the double-precision filter of tpt-reference.ts.
 */
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { PyRandom, RawRig, f2w, w2f } from '@digi/sharc-rig-kit';
import { coefsOf, filtered, type Band } from './tpt-reference.ts';

const REPO = path.resolve(import.meta.dirname, '../../..');
const INCLUDES = [path.join(REPO, 'sdk/dsp/contract'), path.join(REPO, 'sdk')];
const f = Math.fround;
const BLOCK = 32;

// byte addresses (L2); the test pokes the same words by their normal-word address
const RECORDS = 0x20080000;
const STATE = 0x20080400;
const FREQUENCIES = 0x20080800;
const CELL = 0x20080c00; // blocks left, block pointer, pairs, input level
const AUDIO = 0x200c0000;
const nw = (byte: number): number => byte / 4;
const PAIRS = 4;
const RECORD_WORDS = 10 * PAIRS;
const STATE_WORDS = 4 * PAIRS;
const CONSTS = { M5: 0, M6: 1, M7: 0xffffffff, M14: 1, MODE1: 0x10000, L0: 0, L1: 0, L2: 0, L3: 0, L4: 0, L5: 0 };

const HARNESS = `
#include "dk_filter.inc"
#include "dsp/util/recip.inc"
#include "dsp/util/tan.inc"
#include "dsp/util/simd.inc"
#include "dsp/filter/svf_coefs.inc"
#include "dsp/filter/svf_level.inc"
#include "dsp/filter/rbank.inc"
#include "dsp/filter/rbank_coefs.inc"
.SECTION/PM seg_pmco;
.GLOBAL _h_run;
.GLOBAL _h_coefs;
.GLOBAL _h_level;
// one block after another, in place
_h_run:
    I4 = ${CELL};
    R0 = DM(1, I4);
    I3 = R0;
    R8 = DM(2, I4);
    F9 = DM(3, I4);
    I1 = ${RECORDS};
    I2 = ${STATE};
    CALL _dk_rbank;
    I4 = ${CELL};
    R0 = DM(1, I4);
    R1 = 128;
    R0 = R0 + R1;
    DM(1, I4) = R0;
    R0 = DM(0, I4);
    R1 = 1;
    R0 = R0 - R1;
    DM(0, I4) = R0;
    IF NE JUMP _h_run;
    RTS;
_h_coefs:
    I0 = ${FREQUENCIES};
    I1 = ${RECORDS};
    R8 = ${PAIRS};
    JUMP _dk_rbank_coefs;
_h_level:
    JUMP _dk_svf_level;
`;

let rig: RawRig;

beforeAll(async () => {
  rig = await RawRig.open({ objects: [{ text: HARNESS, includes: INCLUDES, base: 0xb90000 }], returnSw: 0xb9f000 });
}, 120_000);

afterAll(async () => {
  await rig.close();
});

const poke = (address: number, words: readonly number[]): void => words.forEach((w, i) => rig.poke(address + i, w));
const floats = async (address: number, count: number): Promise<number[]> =>
  (await rig.peek(address, count)).map((w) => w2f(w ?? 0));
const regs = (extra: Record<string, number> = {}) => ({ ...CONSTS, I6: 0x08021000, I7: 0x08021000, ...extra });

/** Coefficient records of `bands` (two to a record), as the reference computes them. */
function loadRecords(bands: readonly Band[]): void {
  bands.forEach((band, i) => {
    const c = coefsOf(band);
    [c.ka1, c.e1, c.a2d, c.ka2, c.a3d].forEach((v, word) => rig.poke(nw(RECORDS) + 10 * (i >> 1) + 2 * word + (i & 1), f2w(v)));
  });
}

const clear = (): void => poke(nw(STATE), Array<number>(STATE_WORDS).fill(0));

/** `x` (whole blocks) through the bank in one call. */
async function bank(x: ArrayLike<number>, pairs = PAIRS, level = 1): Promise<number[]> {
  const blocks = x.length / BLOCK;
  for (let i = 0; i < x.length; i++) rig.poke(nw(AUDIO) + i, f2w(x[i]!));
  poke(nw(CELL), [blocks, AUDIO, pairs, f2w(level)]);
  const res = await rig.call('_h_run', regs(), { reads: [[nw(AUDIO), x.length]], maxSteps: 2000 * blocks });
  expect(res.halt).toBe('breakpoint');
  return res.reads[0]!.map((w) => w2f(w ?? 0));
}

const noise = (seed: number, n: number, amp: number): number[] => {
  const g = new PyRandom(seed);
  return Array.from({ length: n }, () => f(g.uniform(-amp, amp)));
};
const maxAbs = (a: readonly number[]): number => a.reduce((m, v) => Math.max(m, Math.abs(v)), 0);

// eight unrelated bands: each must land in its own element of its own pair
const BANDS: Band[] = [110, 180, 320, 700, 1300, 2900, 6100, 12000].map((hz, i) => ({ hz, q: 1 + 3 * i, gain: 0.1 + 0.05 * i }));

describe('sdk/dsp bank of bandpass bands on the rig', () => {
  it('sums its bands as the double-precision filter does, for any number of pairs', async () => {
    for (const pairs of [1, 4]) {
      const x = noise(7, 64 * BLOCK, 0.3);
      loadRecords(BANDS);
      clear();
      const out = await bank(x, pairs, 0.5);
      // at held coefficients a level on the input is a level on the output
      const want = filtered(BANDS.slice(0, 2 * pairs), x).map((v) => 0.5 * v);
      expect(Math.max(...out.map((v, n) => Math.abs(v - want[n]!)))).toBeLessThan(5e-6);
    }
  });

  it('rings down with no tiny value left', async () => {
    for (const hz of [20, 5000]) {
      loadRecords(BANDS.map((b) => ({ ...b, hz, q: 50 })));
      clear();
      await bank(noise(3, 256 * BLOCK, 1));
      let last: number[] = [];
      for (let c = 0; c < 140; c++) {
        last = await bank(Array<number>(256 * BLOCK).fill(0));
        if (maxAbs(last) === 0) break;
      }
      // at 20 Hz rounding holds the tail far above the smallest normal float32 (1.2e-38); at 5 kHz it ends in exact zero
      expect(maxAbs(last), `${hz} Hz: the tail`).toBeLessThan(1e-12);
      const state = await floats(nw(STATE), STATE_WORDS);
      expect(state.filter((v) => v !== 0 && Math.abs(v) < 1e-30), `${hz} Hz: the state`).toEqual([]);
    }
  }, 600_000);

  it('makes the records of eight frequencies and one resonance', async () => {
    const hz = [20, 55, 220, 880, 3520, 9000, 15000, 21600];
    const q = 12;
    hz.forEach((v, i) => rig.poke(nw(FREQUENCIES) + i, f2w(v / 48000)));
    poke(nw(RECORDS), Array<number>(RECORD_WORDS).fill(0));
    const res = await rig.call('_h_coefs', regs({ R14: f2w(1 / q) }));
    expect(res.halt).toBe('breakpoint');
    const words = await floats(nw(RECORDS), RECORD_WORDS);
    hz.forEach((v, i) => {
      // ks = 1: the gain at the centre is q
      const want = coefsOf({ hz: v, q, gain: q });
      const at = 10 * (i >> 1) + (i & 1);
      [want.ka1, want.e1, want.a2d, want.ka2, want.a3d].forEach((w, word) =>
        expect(Math.abs(words[at + 2 * word]! - w), `band ${i}, word ${word}`).toBeLessThan(4e-6 * Math.max(1, Math.abs(w))),
      );
    });
  });

  it('takes the level of equally spaced bands: one over the gain they add up to', async () => {
    for (const [bands, spacing, q] of [
      [8, 0, 0.7],
      [8, 0, 50],
      [8, 0.3, 9],
      [8, 2, 0.7],
      [8, 2, 50],
      [6, 0.3, 9],
      [5, 0.3, 9],
      [2, 0.3, 9],
    ] as const) {
      const u = 2 ** spacing;
      const middle = Math.floor((bands - 1) / 2);
      let sum = 0;
      for (let i = 0; i < bands; i++) sum += 1 / Math.sqrt(1 + q * q * (u ** (i - middle) - u ** (middle - i)) ** 2);
      const res = await rig.call('_h_level', regs({ R8: bands, R13: f2w(u), R14: f2w(1 / q) }), { readRegs: ['R15'] });
      expect(res.halt).toBe('breakpoint');
      expect(Math.abs(w2f(res.regs.R15! >>> 0) * q * sum - 1), `${bands} bands, spacing ${spacing}, Q ${q}`).toBeLessThan(1e-5);
    }
  });
});
