// test/sharc-shapes on the SHARC-only rig: every probe (value of the PROBE parameter) writes, in every block and whatever the note, the
// result of its own arithmetic. `MODELS` computes each result in float32 (and in 32-bit and 80-bit integers) from the formulas in the
// header of src/dsp/sharc_shapes.s, so a probe that does less or other work than it states fails here, on both devices. Behaviour the
// rig shows, not the real device: the flush-to-zero and saturation rules of the models are those of the SHARC+ manual, and a device run
// is what confirms them (docs/INSTRUMENTATION.md "SHARC shapes").
import { describe, expect, it } from 'vitest';
import { DEVICES, MachineRig, machineSpec, moduleInstructions } from '@digi/sharc-rig-kit';

const MODULE = 'test/sharc-shapes';
const f = Math.fround;
const X = (i: number) => (((i * 37) & 127) - 64) / 128;
const C = (i: number) => (((i * 11) & 15) + 1) / 32;
const bits = (v: number) => new Int32Array(new Float32Array([v]).buffer)[0]!;
const range = (n: number) => Array.from({ length: n }, (_, i) => i);
/** The output scale of the probes: 2^-20. */
const SCALE = 2 ** -20;
/** A float32 result goes through the operation that flushes values below the smallest normal float to zero. */
const flush = (v: number) => (Math.abs(v) < 2 ** -126 ? 0 : v);

const MODELS: Record<string, () => number> = {
  idle: () => 0,
  mac: () => {
    let sum = 0;
    const p = range(128).map((i) => f(X(i) * C(i)));
    for (const v of p) sum = f(sum + v);
    return f(f(sum + p[0]!) + p[127]!);
  },
  imm: () => {
    let [s1, s2] = [1, -1];
    for (let k = 0; k < 96; k++) {
      const a = f(f(f(s1 * 0.5) + f(s2 * 0.25)) + 0.125);
      const b = f(f(s1 * 0.25) + f(s2 * 0.5));
      [s1, s2] = [a, b];
    }
    return f(s1 + s2);
  },
  cnt: () => {
    let [a, b] = [0, 0];
    for (let i = 0; i < 128; i++) {
      a = f(a + f(X(i) * X(i)));
      b = f(b - X(i));
    }
    return f(a + b);
  },
  br: () => branchLoop(),
  brd: () => branchLoop(),
  simd: () => {
    // X element of pair k is x[2k] (scale 0.5), Y element x[2k+1] (scale 0.25)
    let [x3, x4, y3] = [0, 0, 0];
    for (let k = 0; k < 64; k++) {
      x3 = f(x3 + f(X(2 * k) * 0.5));
      x4 = f(x4 + X(2 * k));
      y3 = f(y3 + f(X(2 * k + 1) * 0.25));
    }
    return f(f(x3 + y3) + x4);
  },
  abs: () => {
    let [a, b] = [1, 1];
    for (let k = 0; k < 96; k++) [a, b] = [b, (a + b) >>> 0];
    return ((b + 1) >>> 0) & 0xfff;
  },
  mr: () => {
    // MRF += x x overflows 32 bits (the saturating read gives 0x7fffffff); MRB += x c is read as bits 63:32 of the 80-bit value
    let [mrf, mrb] = [0n, 0n];
    for (let i = 0; i < 128; i++) {
      const x = BigInt(bits(X(i)));
      mrf += x * x;
      mrb += x * BigInt(bits(C(i)));
    }
    // SAT (SI) clamps the signed 80-bit accumulator to int32 (PRM Table 3-5), for MRF and for MRB
    const clamp = (v: bigint) => Number(v > 0x7fffffffn ? 0x7fffffffn : v < -0x80000000n ? -0x80000000n : v);
    const mr1b = Number((BigInt.asUintN(80, mrb) >> 32n) & 0xffffffffn);
    return ((clamp(mrf) ^ clamp(mrb) ^ mr1b) >>> 0) & 0xfff;
  },
  alu: () => {
    let acc = 0;
    for (let i = 0; i < 128; i++) {
      const x = bits(X(i)) >>> 0;
      const r3 = ((x << 5) ^ x) >>> 0;
      const r5 = (r3 + x) >>> 0;
      const r6 = (r5 & r3) >>> 0;
      const r7 = r6 >>> 3;
      const r2 = (r5 >>> 8) & 0xf;
      const r3b = ((r7 | (1 << 9)) | r2) >>> 0;
      const r8 = Math.max(x | 0, r5 | 0);
      const r9 = Math.min(r3b | 0, r8);
      acc = (acc ^ r9) >>> 0;
    }
    return acc & 0xfff;
  },
  call: () => {
    let [f1, f3, f4] = [0, 0, 0];
    for (let k = 0; k < 64; k++) {
      f1 = f(f(f(f1 * 0.5) + 1) - 0.125);
      f1 = f(f1 * 0.5);
      f3 = f(f3 + f1);
      f4 = f(f4 + f1);
    }
    return f(f3 + f4);
  },
  ind: () => {
    let [f2, f3, f4] = [1, 0, 0];
    for (let k = 0; k < 64; k++) {
      f2 = f(f(f2 * 0.5) + 0.0625);
      f3 = f(f3 + f2);
      f4 = f(f(f4 + f3) * 0.75);
    }
    return f4;
  },
  den: () => {
    let [f2, f3] = [0, 0];
    for (let k = 0; k < 96; k++) {
      const under = flush(f(f(1e-30) * f(1e-30)));
      f2 = f(f2 + 0.5); // the denormal operand counts as zero
      f3 = f(f3 + under);
    }
    return f(f2 + f3);
  },
  cond: () => {
    let [a, b, c] = [0, 0, 0];
    for (let i = 0; i < 128; i++) {
      const x = X(i);
      if (x > 0.125) a = f(a + x);
      else b = f(b - x);
      if (x < 0) c = f(c + x);
    }
    return f(f(a + b) + c);
  },
  // a short-word cell adding 7, 96 times, below 2^16
  abss: () => 96 * 7,
  absw: () => {
    let [d, e, g] = [1, 3, 0];
    for (let k = 0; k < 96; k++) {
      d = (d + e) >>> 0;
      e = (e ^ d) >>> 0;
      g = (g + e) >>> 0;
    }
    return (g & 0xfff) + 1;
  },
  c4a: () => {
    // odd count: R8 += R1 and store R1 at I1 (post +1); even: R7 += R3 (the load of the step before) and load R3 from I2 (post +1)
    const mem = range(64).map(() => 0);
    let [i1, i2, r3, r7, r8] = [0, 0, 0, 0, 0];
    for (let r1 = 1; r1 <= 96; r1++) {
      if (r1 & 1) {
        r8 += r1;
        mem[i1++] = r1;
      } else {
        r7 += r3;
        r3 = mem[i2++]!;
      }
    }
    return r7 + r8 + 4 * i1; // an immediate offset counts words and moves the byte address of I1 by 4 each
  },
  c4b: () => {
    // the same transfers without a compute, then R7 += R3 in every iteration
    const mem = range(64).map(() => 0);
    let [i1, i2, r3, r7] = [0, 0, 0, 0];
    for (let r1 = 1; r1 <= 96; r1++) {
      if (r1 & 1) mem[i1++] = r1;
      else r3 = mem[i2++]!;
      r7 += r3;
    }
    return r7 + 4 * i1;
  },
  c7a: () => modifyLoop(true),
  c7b: () => modifyLoop(false),
  cslot: () => {
    // `IF NE DM(I1, 1) = R1` in the second slot: stores the counter 95 .. 1 while the jump is taken, nothing in the last iteration
    const mem: number[] = [];
    let [f3, f4] = [0, 0];
    for (let r1 = 95; r1 >= 0; r1--) {
      f3 = f(f(f3 + 0.0625) * 0.75);
      f4 = f(f4 + f3);
      if (r1 !== 0) mem.push(r1);
    }
    return f(f4 + (mem[0]! + mem[94]!));
  },
};

/** 18 and 19: the store pointer I1 moves in odd iterations and the load pointer I2 in even ones; `compute` says whether the adds are
 * the conditional compute of the modify (R8 += R1 odd, R7 += R3 even) or run every iteration. */
function modifyLoop(compute: boolean): number {
  const mem = range(64).map(() => 0);
  let [i1, i2, r3, r7, r8] = [0, 0, 0, 0, 0];
  for (let r1 = 1; r1 <= 96; r1++) {
    mem[i1] = r1;
    r3 += r1;
    if (!compute) {
      r8 += r1;
      r7 += r3;
    }
    if (r1 & 1) {
      if (compute) r8 += r1;
      i1++;
    } else {
      if (compute) r7 += r3;
      i2++;
    }
  }
  return r7 + r8 + i1 + i2 + mem[i1]!;
}

function branchLoop(): number {
  let [f3, f4] = [0, 0];
  for (let k = 0; k < 96; k++) {
    f3 = f(f(f3 + 0.0625) * 0.75);
    f4 = f(f4 + f3);
  }
  return f4;
}

const IDS = Object.keys(MODELS);

describe.each(DEVICES)('%s', (device) => {
  describe.each(IDS.map((id, n) => [id, n] as const))('probe %s', (id, value) => {
    it('writes the result of its own arithmetic, the same in every block, with a fixed instruction count', async () => {
      const spec = machineSpec(`${MODULE}#probe`, device);
      expect(spec).not.toBeNull();
      const rig = await MachineRig.open(spec!, { profile: true });
      try {
        const expected = f(f(MODELS[id]!()) * SCALE);
        const counts: number[] = [];
        for (const [note, vel] of [
          [36, 20],
          [84, 127],
        ] as const) {
          rig.setParam('probe', value << 8);
          rig.setNote(note, vel);
          rig.trigger();
          for (let k = 0; k < 5; k++) {
            const b = await rig.block('friendly');
            expect(b.returned, `block ${k} returned`).toBe(true);
            expect(b.faults, `block ${k} faults`).toBe(0);
            // block 0 of a note on a device with staged notes runs no module code
            if (k < 2) continue;
            expect(b.samples, `block ${k}`).toEqual(b.samples.map(() => expected));
            counts.push(moduleInstructions(rig.built, b));
          }
        }
        expect(counts.length).toBe(6);
        expect(counts, 'instructions per block').toEqual(counts.map(() => counts[0]));
        expect(counts[0]).toBeGreaterThan(0);
      } finally {
        await rig.close();
      }
    }, 120_000);
  });

  it('counts the samples it played in state word 0 from the note-on, so its voice can end', async () => {
    const rig = await MachineRig.open(machineSpec(`${MODULE}#probe`, device)!);
    try {
      const word = rig.built.state + rig.built.stride * rig.track;
      rig.setParam('probe', 1 << 8);
      rig.setNote(60, 100);
      rig.trigger();
      const counts: number[] = [];
      for (let k = 0; k < 6; k++) counts.push(((await rig.block('friendly', [[word, 1]])).extra[0]?.[0] ?? NaN) | 0);
      // every block of the voice adds 32 samples (block 0 of a note on a device with staged notes runs no module code)
      expect(counts.at(-1)).toBeGreaterThanOrEqual(32 * 4);
      expect(counts.slice(-4).map((c, i, all) => c - (all[i - 1] ?? c - 32))).toEqual([32, 32, 32, 32]);
    } finally {
      await rig.close();
    }
  }, 120_000);

  it('runs the idle probe for a value past the last probe', async () => {
    const rig = await MachineRig.open(machineSpec(`${MODULE}#probe`, device)!, { profile: true });
    try {
      rig.setParam('probe', 127 << 8);
      rig.setNote(60, 100);
      rig.trigger();
      let last: number[] = [];
      for (let k = 0; k < 4; k++) last = (await rig.block('friendly')).samples;
      expect(last).toEqual(last.map(() => 0));
    } finally {
      await rig.close();
    }
  }, 120_000);
});
