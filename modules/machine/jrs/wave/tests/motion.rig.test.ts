import { describe, expect, it } from 'vitest';
import {
  type CallResult,
  FRIENDLY,
  MachineRig,
  type OpQueue,
  OUT,
  RETURN_SW,
  type RigPort,
  STACK,
  amplitudeAt,
  machineSpec,
  nw,
  publish,
  rms,
  writePlanes,
} from '@digi/sharc-rig-kit';

// jrs/wave on the SHARC-only rig: what the table cases of rig/wave.toml cannot state. Parameter moves (a p-lock's jump, an LFO's block
// steps) leave no click, and the second note of a voice (`_wave_note2`, the PARA interface of src/dsp/wave.s) adds its own tone.
// The tables are raw (no mips): four frames of 2048 samples, sin(x), sin(2x), sin(3x) and -sin(x) in table A, the same in another
// order in table B, at 12000 of 32768. At note 45 (110 Hz) the steepest steady signal is the third harmonic, so a larger sample step
// than its slope allows is a click.
const AMP = (12000 / 32768) * 0.5 * (25600 / 32512); // a table's level at velocity 100
const HZ = 110;
const NOTE = 45;
const STEADY = AMP * 2 * Math.PI * 3 * (HZ / 48000); // the largest sample step of sin(3x)
const GLIDE = (2 * AMP) / 32; // a reader that moves a frame a block crossfades two frames over 32 samples
const PLANE_A = nw(0x200e8000);
const PLANE_B = nw(0x200f0000);

const frame = (harmonic: number, sign = 1): number[] =>
  Array.from({ length: 2048 }, (_, i) => Math.round(sign * 12000 * Math.sin((2 * Math.PI * harmonic * i) / 2048)));
const TABLE_A = [...frame(1), ...frame(2), ...frame(3), ...frame(1, -1)];
const TABLE_B = [...frame(3), ...frame(1, -1), ...frame(2), ...frame(1)];

type Params = Record<string, number>;
const unit = (v: number): number => Math.round(Math.max(0, Math.min(127, v)) * 256);

async function open(): Promise<MachineRig> {
  const spec = machineSpec('jrs/wave', 'dt2')!;
  const rig = await MachineRig.open(spec, { recordStores: true });
  const poke = (a: number, w: number): void => rig.poke(a, w);
  const rec = nw(rig.built.data[spec.sampleRecords!]!);
  writePlanes(poke, TABLE_A, TABLE_A, PLANE_A, PLANE_A);
  writePlanes(poke, TABLE_B, TABLE_B, PLANE_B, PLANE_B);
  publish(poke, rec, 0, TABLE_A.length, 48000, 1, 7, PLANE_A, PLANE_A);
  publish(poke, rec, 1, TABLE_B.length, 48000, 1, 9, PLANE_B, PLANE_B);
  return rig;
}

/** A note of `blocks` blocks; `at(k)` gives the parameter units of block k. Returns the samples. */
async function play(blocks: number, at: (k: number) => Params, note = NOTE): Promise<number[]> {
  const rig = await open();
  const out: number[] = [];
  try {
    rig.setNote(note, 100);
    for (let k = 0; k < blocks; k++) {
      rig.setParams(Object.entries(at(k)).map(([id, v]) => [id, unit(v)] as const));
      if (k === 0) rig.trigger();
      const b = await rig.block();
      expect([b.returned, b.halt, b.faults, b.foreign, b.contextBad], `block ${k} is clean`).toEqual([true, "breakpoint", 0, [], []]);
      out.push(...b.samples);
    }
  } finally {
    await rig.close();
  }
  return out;
}

const largestStep = (x: readonly number[]): number => x.reduce((m, v, i) => (i ? Math.max(m, Math.abs(v - x[i - 1]!)) : m), 0);
const REST: Params = { position_a: 0, position_b: 0, blend: 0, warp: 64, detune: 64 };
/** A slow triangle 0 .. 1 with a period of `blocks` blocks: an LFO as the track sends it, one value a block. */
const lfo = (k: number, blocks: number): number => 1 - Math.abs(((k % blocks) / blocks) * 2 - 1);

describe('jrs/wave parameter moves', () => {
  it('a jump of POS A glides over the frames without a click', async () => {
    const x = await play(450, (k) => ({ ...REST, position_a: k >= 150 ? 127 : 0 }));
    expect(largestStep(x)).toBeLessThan(1.25 * (STEADY + GLIDE));
    // 150 blocks are 11 periods: the first frame is sin(x), the last one -sin(x), three blocks after the jump
    const [first, last] = [x.slice(0, 4800), x.slice(300 * 32, 450 * 32)];
    expect(amplitudeAt(first, HZ)).toBeCloseTo(AMP, 3);
    expect(amplitudeAt(last, HZ)).toBeCloseTo(AMP, 3);
    expect(amplitudeAt(last, 3 * HZ)).toBeLessThan(0.01 * AMP);
    expect(first.reduce((sum, v, i) => sum + v * last[i]!, 0)).toBeLessThan(0);
  });

  it('POS A under an LFO passes every frame', async () => {
    const x = await play(240, (k) => ({ ...REST, position_a: 127 * lfo(k, 120) }));
    expect(largestStep(x)).toBeLessThan(1.25 * (STEADY + GLIDE));
    // the middle of the rise is frame 1.5: the second and third harmonics, no fundamental
    const mid = x.slice(28 * 32, 32 * 32);
    expect(rms(mid)).toBeGreaterThan(0.2 * AMP);
  });

  it('a jump of BLND between two different frames ramps over the block', async () => {
    const x = await play(320, (k) => ({ ...REST, blend: k >= 150 ? 127 : 0 }));
    // reader A plays sin(x), reader B (table B, frame 0) sin(3x)
    expect(largestStep(x)).toBeLessThan(1.25 * STEADY + AMP / 32);
    expect(amplitudeAt(x.slice(0, 4800), 3 * HZ)).toBeLessThan(0.01 * AMP);
    expect(amplitudeAt(x.slice(160 * 32, 310 * 32), 3 * HZ)).toBeCloseTo(AMP, 3);
    expect(amplitudeAt(x.slice(160 * 32, 310 * 32), HZ)).toBeLessThan(0.01 * AMP);
  });

  it('WARP under an LFO and at a jump bends without a step', async () => {
    const lfoRun = await play(240, (k) => ({ ...REST, warp: 127 * lfo(k, 60) }));
    const jump = await play(96, (k) => ({ ...REST, warp: Math.floor(k / 8) % 2 ? 127 : 0 }));
    // the bend steepens the phase up to 3 times; a jump moves the phase by up to 0.19 of a cycle over one block
    const bound = 3 * (AMP * 2 * Math.PI * (HZ / 48000)) + (AMP * 2 * Math.PI * 0.19) / 32;
    expect(largestStep(lfoRun)).toBeLessThan(1.25 * bound);
    expect(largestStep(jump)).toBeLessThan(1.25 * bound);
    const plain = await play(150, () => REST);
    expect(amplitudeAt(plain, 2 * HZ)).toBeLessThan(0.01 * AMP);
    expect(amplitudeAt(await play(150, () => ({ ...REST, warp: 127 })), 3 * HZ)).toBeGreaterThan(0.05 * AMP);
  });

  it('DET under an LFO moves the pitch of reader B without a step', async () => {
    const x = await play(240, (k) => ({ ...REST, blend: 127, position_b: 127, detune: 64 + 63 * (2 * lfo(k, 80) - 1) }));
    // reader B plays sin(x) of table B up to an octave up
    expect(largestStep(x)).toBeLessThan(1.25 * 2 * (AMP * 2 * Math.PI * (HZ / 48000)));
    expect(rms(x)).toBeGreaterThan(0.6 * AMP);
  });

  it('all five move at once, as five p-locks on a step do', async () => {
    const x = await play(120, (k) => {
      const s = Math.floor(k / 10) % 3;
      return {
        position_a: [0, 100, 40][s]!,
        position_b: [127, 0, 64][s]!,
        blend: [20, 110, 64][s]!,
        warp: [64, 100, 20][s]!,
        detune: [64, 70, 58][s]!,
      };
    });
    // both readers, bent (slope up to 1.6 at WARP 100) and detuned a little: three harmonics at most each
    expect(largestStep(x)).toBeLessThan(1.25 * (1.6 * STEADY + GLIDE + (AMP * 2 * Math.PI * 0.19) / 32 + AMP / 32));
    expect(rms(x)).toBeGreaterThan(0.1 * AMP);
  });
});

describe('jrs/wave second note', () => {
  /** Calls `_wave_note2` the way the adapter calls render, after a block of the first note; returns the block with both notes. */
  async function second(rig: MachineRig, note: number[]): Promise<{ samples: number[]; instructions: number }> {
    // The kit has no call for a module's extra entry: the rig's own queue and port make it (the same ops MachineRig.block sends).
    const { q, port } = rig as unknown as { q: OpQueue; port: RigPort };
    const record = nw(OUT + 0xc00);
    note.forEach((w, i) => q.poke(record + i, w));
    q.push({
      call: {
        pc: rig.built.symbols._wave_note2!,
        regs: { ...FRIENDLY, R4: rig.built.state, R8: OUT + 0xc00, R12: OUT, I13: RETURN_SW, I6: STACK, I7: STACK },
        max_steps: rig.stepLimit,
        reads: [[nw(OUT), 32]],
        read_regs: ['I7'],
      },
    });
    const [res] = (await port.run(q.take())) as [CallResult];
    expect(res.halt === 'breakpoint' && res.final_pc === RETURN_SW, 'the second note returns').toBe(true);
    const f = new Float32Array(new Uint32Array(res.reads[0]!).buffer);
    return { samples: Array.from(f), instructions: res.instructions };
  }
  const f32 = (v: number): number => new Uint32Array(new Float32Array([v]).buffer)[0]!;

  it('adds its own pitch, gain and position to the block', async () => {
    const rig = await open();
    const out: number[] = [];
    const cost: number[] = [];
    try {
      rig.setParams(Object.entries(REST).map(([id, v]) => [id, unit(v)] as const));
      rig.setNote(NOTE, 100);
      rig.trigger();
      for (let k = 0; k < 150; k++) {
        const b = await rig.block('friendly');
        expect(b.returned && !b.faults, `block ${k}`).toBe(true);
        // a fifth above (note 52), half the first note's level, on frame 1 of table A (sin 2x): POS A offset 1 / 3
        const s = await second(rig, [1, 52 * 256, f32(0.5 * (25600 / 32512)), f32(1 / 3), 0]);
        out.push(...s.samples);
        cost.push(s.instructions);
      }
    } finally {
      await rig.close();
    }
    const fifth = 440 * 2 ** ((52 - 69) / 12);
    const steady = out.slice(32);
    expect(amplitudeAt(steady, HZ)).toBeCloseTo(AMP, 2);
    expect(amplitudeAt(steady, 2 * fifth)).toBeCloseTo(AMP / 2, 2);
    expect(amplitudeAt(steady, fifth)).toBeLessThan(0.01 * AMP);
    // the new note's gain ramps up over its first block: no step at the start
    expect(largestStep(out.slice(0, 64))).toBeLessThan(1.25 * (AMP * 2 * Math.PI * (HZ / 48000) + 2 * (AMP / 2) * 2 * Math.PI * (fifth / 48000) + AMP / 64));
    console.log(`second note: ${Math.max(...cost.slice(2))} instructions a block (one reader)`);
  });
});

describe('jrs/wave envelope', () => {
  /** A note with the page words of track 0 set (ATK, DEC, SUS, REL, AMT, DEST in knob units), released at block `releaseAt`. */
  async function playEnv(blocks: number, words: number[], releaseAt = -1): Promise<number[]> {
    const rig = await open();
    const out: number[] = [];
    try {
      const at = nw(rig.built.data._dk_page_word!);
      words.forEach((v, i) => rig.poke(at + i, unit(v)));
      rig.setParams(Object.entries(REST).map(([id, v]) => [id, unit(v)] as const));
      rig.setNote(NOTE, 100);
      for (let k = 0; k < blocks; k++) {
        if (k === 0) rig.trigger();
        if (k === releaseAt) rig.release();
        const b = await rig.block();
        expect([b.returned, b.halt, b.faults, b.foreign, b.contextBad], `block ${k} is clean`).toEqual([true, 'breakpoint', 0, [], []]);
        out.push(...b.samples);
      }
    } finally {
      await rig.close();
    }
    return out;
  }
  const window = (x: number[], block: number): number[] => x.slice(block * 32, (block + 150) * 32);

  it('rises, decays to SUS and moves BLND with AMT', async () => {
    // reader A plays sin(x), reader B sin(3x): the envelope opens BLND to B (ATK 40: 12 ms a step) and lets it fall back (DEC 70, SUS 0)
    const x = await playEnv(1000, [40, 70, 0, 20, 127, 3]);
    expect(largestStep(x)).toBeLessThan(1.25 * STEADY + AMP / 32);
    expect(amplitudeAt(window(x, 50), 3 * HZ)).toBeGreaterThan(0.4 * AMP);
    expect(amplitudeAt(window(x, 850), 3 * HZ)).toBeLessThan(0.05 * AMP);
    expect(amplitudeAt(window(x, 850), HZ)).toBeGreaterThan(0.9 * AMP);
    // without a destination nothing moves
    const off = await playEnv(200, [40, 70, 0, 20, 127, 0]);
    expect(amplitudeAt(window(off, 50), 3 * HZ)).toBeLessThan(0.01 * AMP);
  });

  it('holds at SUS while the note is held and releases with REL', async () => {
    const x = await playEnv(600, [0, 0, 127, 30, 127, 3], 300);
    expect(largestStep(x)).toBeLessThan(1.25 * STEADY + AMP / 32);
    expect(amplitudeAt(window(x, 150), 3 * HZ)).toBeCloseTo(AMP, 2);
    expect(amplitudeAt(window(x, 150), HZ)).toBeLessThan(0.02 * AMP);
    expect(amplitudeAt(window(x, 450), HZ)).toBeCloseTo(AMP, 2);
    expect(amplitudeAt(window(x, 450), 3 * HZ)).toBeLessThan(0.02 * AMP);
  });

  it('a negative AMT on POS A and a positive one on WARP reach their targets', async () => {
    // POS A rests on the last frame (-sin x); the envelope at SUS 127 with AMT -64 pulls it to the first (sin x)
    const rest = await play(300, () => ({ ...REST, position_a: 127 }));
    const pulled = await (async () => {
      const rig = await open();
      const out: number[] = [];
      try {
        const at = nw(rig.built.data._dk_page_word!);
        [0, 0, 127, 0, 0, 1].forEach((v, i) => rig.poke(at + i, unit(v)));
        rig.setParams(Object.entries({ ...REST, position_a: 127 }).map(([id, v]) => [id, unit(v)] as const));
        rig.setNote(NOTE, 100);
        rig.trigger();
        for (let k = 0; k < 300; k++) out.push(...(await rig.block()).samples);
      } finally {
        await rig.close();
      }
      return out;
    })();
    // 150 blocks are 11 periods: the same window of both runs, opposite in phase once the reader has glided to frame 0
    const [a, b] = [window(rest, 150), window(pulled, 150)];
    expect(a.reduce((sum, v, i) => sum + v * b[i]!, 0)).toBeLessThan(0);
    const bent = await playEnv(300, [0, 0, 127, 0, 127, 4]);
    expect(amplitudeAt(window(bent, 150), 3 * HZ)).toBeGreaterThan(0.05 * AMP);
  });
});
