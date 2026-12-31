/**
 * The single state-variable band (`_dk_svf_bp`, sdk/dsp/filter/svf.inc) and the step macros `DK_EXP2` and `DK_TAN`, on the
 * SHARC-only rig. The band is compared bit for bit with a float32 model of its loop.
 */
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { PyRandom, RawRig, f2w, w2f } from '@digi/sharc-rig-kit';

const REPO = path.resolve(import.meta.dirname, '../../..');
const INCLUDES = [path.join(REPO, 'sdk/dsp/contract'), path.join(REPO, 'sdk')];
const f = Math.fround;
const FS = 48000;
const BLOCK = 32;
const BAND = 0x08020000; // normal-word addresses
const ARGS = 0x08020800;
const STACK = 0x08021000;
const IN = 0x08030000;
const OUT = 0x08040000;
const MODE1 = 0x10000; // RND32 on, TRUNCATE off, PEYEN off (the module contract)
const CONSTS = { M5: 0, M6: 1, M7: 0xffffffff, M14: 1, MODE1 };

const HARNESS = `
#include "dk_machine.inc"
#include "dsp/contract/call.inc"
#include "dsp/util/recip.inc"
#include "dsp/util/exp2.inc"
#include "dsp/util/tan.inc"
#include "dsp/filter/svf.inc"
.SECTION/PM seg_pmco;
.GLOBAL _h_bp;
.GLOBAL _h_exp2;
.GLOBAL _h_tan;
_h_bp:
    DK_CALL(_dk_svf_bp, _h_bp_after);
    RTS;
// R15 values from I4 to I0
_h_exp2:
    LCNTR = R15, DO _h_exp2_end UNTIL LCE;
        F0 = DM(I4, M6);
        DK_EXP2(F1, F0, R2, F3, R4, F4);
_h_exp2_end: DM(I0, M6) = F1;
    RTS;
_h_tan:
    LCNTR = R15, DO _h_tan_end UNTIL LCE;
        F0 = DM(I4, M6);
        DK_TAN(F1, F0, F2, F3, F5, R4, F4);
_h_tan_end: DM(I0, M6) = F1;
    RTS;
`;

interface Record7 {
  ic1: number;
  ic2: number;
  ka1: number;
  e1: number;
  a2d: number;
  ka2: number;
  a3d: number;
}

/** One band over a block: the six products and six adds of the loop in their order, each rounded to float32; `out` gets the sum. */
function bandLoop(r: Record7, x: ArrayLike<number>, out: Float32Array): { ic1: number; ic2: number } {
  let { ic1, ic2 } = r;
  for (let n = 0; n < BLOCK; n++) {
    const v3 = f(x[n]! - ic2);
    const p2 = f(r.a2d * ic1);
    const p1 = f(r.ka1 * ic1);
    const p3 = f(r.e1 * ic1);
    const q3 = f(v3 * r.a2d);
    const q2 = f(v3 * r.a3d);
    const q1 = f(v3 * r.ka2);
    const y = f(p1 + q1);
    out[n] = f(y + out[n]!);
    const nic1 = f(p3 + q3);
    const t = f(p2 + q2);
    ic2 = f(ic2 + t);
    ic1 = nic1;
  }
  return { ic1, ic2 };
}

/** The coefficients of svf.inc from g and k, in the order of DK_SVF_COEFS, with an ideal 1 / d. */
function svfCoefs(g: number, k: number, ks: number = k): Omit<Record7, 'ic1' | 'ic2'> {
  const t = f(g * f(g + k));
  const d = f(t + 1);
  const a1 = f(1 / d);
  const a2d0 = f(g * a1);
  const a2d = f(a2d0 + a2d0);
  const a3d = f(g * a2d);
  const ka1 = f(ks * a1);
  const ka2 = f(ka1 * g);
  const e1 = f(f(a1 + a1) - 1);
  return { ka1, e1, a2d, ka2, a3d };
}

let rig: RawRig;

beforeAll(async () => {
  rig = await RawRig.open({ objects: [{ text: HARNESS, includes: INCLUDES, base: 0xb90000 }], returnSw: 0xb9f000 });
}, 120_000);

afterAll(async () => {
  await rig?.close();
});

const poke = (address: number, words: readonly number[]): void => words.forEach((w, i) => rig.poke(address + i, w));
const pokeF = (address: number, x: ArrayLike<number>): void => {
  for (let i = 0; i < x.length; i++) rig.poke(address + i, f2w(x[i]!));
};

describe('sdk/dsp state-variable band and step macros on the rig', () => {
  it('runs a band alone as _dk_svf_bp, adding to the output block, bit-exact to the model loop', async () => {
    const g = new PyRandom(11);
    const gg = f(Math.tan((Math.PI * 1000) / FS));
    const k = f(1 / 4);
    const c = svfCoefs(gg, k);
    const rec = [0.2, -0.1, c.ka1, c.e1, c.a2d, c.ka2, c.a3d, 0].map((v) => f(v));
    const x = Array.from({ length: BLOCK }, () => f(g.uniform(-1, 1)));
    const base = Array.from({ length: BLOCK }, () => f(g.uniform(-1, 1)));
    for (let pass = 0; pass < 2; pass++) {
      poke(BAND, rec.map(f2w));
      pokeF(IN, x);
      pokeF(OUT, base);
      poke(ARGS, [IN, OUT]);
      const res = await rig.call(
        '_h_bp',
        { ...CONSTS, I6: STACK, I7: STACK, R4: BAND, R8: ARGS, R12: 0 },
        { reads: [[OUT, BLOCK], [BAND, 2]] },
      );
      expect(res.halt).toBe('breakpoint');
      const out = Float32Array.from(base);
      const end = bandLoop({ ic1: rec[0]!, ic2: rec[1]!, ka1: rec[2]!, e1: rec[3]!, a2d: rec[4]!, ka2: rec[5]!, a3d: rec[6]! }, x, out);
      expect(res.reads[0]!.map((w) => f(w2f(w ?? 0)))).toEqual(Array.from(out));
      expect(res.reads[1]!.map((w) => f(w2f(w ?? 0)))).toEqual([end.ic1, end.ic2]);
      if (pass === 0) console.log(`_dk_svf_bp: ${res.instructions - 1} instructions with DK_CALL (one band, one block)`);
    }
  });

  it('DK_EXP2 and DK_TAN: maximum relative error over their ranges', async () => {
    const run = async (name: string, xs: number[]): Promise<number[]> => {
      const out: number[] = [];
      for (let i = 0; i < xs.length; i += 2048) {
        const part = xs.slice(i, i + 2048);
        pokeF(IN, part);
        const res = await rig.call(
          name,
          { ...CONSTS, I6: STACK, I7: STACK, I4: IN, I0: OUT, R15: part.length },
          { reads: [[OUT, part.length]] },
        );
        expect(res.halt).toBe('breakpoint');
        out.push(...res.reads[0]!.map((w) => w2f(w ?? 0)));
      }
      return out;
    };
    // 2^x on -30 .. 30, dense, including the integers and the half-integers
    const xe = Array.from({ length: 6000 }, (_, i) => f(-30 + (60 * i) / 5999));
    xe.push(...[-16, -8.5, -0.5, 0, 0.5, 1, 7.5, 16].map(f));
    const ye = await run('_h_exp2', xe);
    const errE = Math.max(...xe.map((x, i) => Math.abs(ye[i]! / 2 ** x - 1)));
    // tan(pi x) on 0 .. 0.45
    const xt = Array.from({ length: 6000 }, (_, i) => f((0.45 * i) / 5999));
    const yt = await run('_h_tan', xt);
    const errT = Math.max(...xt.slice(1).map((x, i) => Math.abs(yt[i + 1]! / Math.tan(Math.PI * x) - 1)));
    console.log(`DK_EXP2 max relative error over -30 .. 30: ${errE.toExponential(2)}; DK_TAN over (0, 0.45]: ${errT.toExponential(2)}`);
    expect(errE).toBeLessThan(2.5e-7);
    expect(errT).toBeLessThan(1.3e-6);
  });
});
