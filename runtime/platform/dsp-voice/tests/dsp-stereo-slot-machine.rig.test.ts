/**
 * core/dsp-voice on the Digitone II and machine contract 1.2 (stereo machines), on the SHARC-only rig: the contract adapter's side of
 * docs/design/dn2-stereo.md.
 *
 * A stereo machine returns DK_STEREO and writes R through `out_r`, the slot's R buffer (`_gs_rbuf`). After the guard the adapter checks R,
 * multiplies it by the engine's constant gain (the stock loop at 0x1c9478 does that to L right after the render hook), and stamps the slot with
 * the block counter. The stamp, the clear of the R stage records at a note-on and after a gap, and the cap of 8 stereo slots per block are the
 * adapter's. The twins and the pan hook are in dsp-stereo-twins.rig.test.ts and dsp-stereo-gain-slot.rig.test.ts. A mono 1.1 machine is
 * unchanged. The fixture machine (tests/fixtures/dsp/stereo-machine.s) runs on the manifest of test/sine: L is 0.25, parameter word 0 selects R
 * (0: 0.5, 1: 16.0 over the bound, 2: NaN). The Digitakt II side is dsp-stereo-pair-machine.rig.test.ts.
 */
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { MachineRig, machineSpec, nw, type MachineBlock } from '@digi/sharc-rig-kit';

const FIXTURE = path.resolve(import.meta.dirname, '../../../../tests/fixtures/dsp/stereo-machine.s');
const ENGINE_GAIN = 0x3fcade01;
const NAN = 0xffffffff;
// [symbol, bytes per slot, words]: the R records of the stock stages
const STAGE_RECORDS = [
  ['_gs_fo_rec', 112, 28],
  ['_gs_uy_rec', 32, 8],
  ['_gs_gain_rec', 44, 11],
  ['_gs_c5_rec', 212, 53],
  ['_gs_hd_rec', 20, 5],
  ['_gs_c1_rec', 204, 51],
  ['_gs_c2_rec', 300, 75],
  ['_gs_c3_rec', 236, 59],
  ['_gs_rg_rec', 72, 18],
] as const;

const f32bits = (x: number): number => new Uint32Array(new Float32Array([x]).buffer)[0]!;
const bitsF32 = (w: number): number => new Float32Array(new Uint32Array([w]).buffer)[0]!;
const zeros = (n: number): number[] => Array.from({ length: n }, () => 0);
const only = (xs: number[], v: number) => xs.every((x) => x === Math.fround(v));
/** An R record after the clear of a note-on or a gap: zeros, but the ring stage's fill status (word 17) is 1 as the stock reset leaves it. */
const restarted = (name: string, size: number) => Array.from({ length: size }, (_, k) => (name === '_gs_rg_rec' && k === 17 ? 1 : 0));

/** The adapter's state after the last block played: what a Python test peeked between blocks. */
interface State {
  heartbeat: number;
  stamp: (number | null)[];
  seen: (number | null)[];
  ns: number;
  cnt: number[];
  health: number;
  rBlock0: (number | null)[];
  rec: Map<string, (number | null)[]>; // `${name}:${slot}`
}

class Stereo {
  private last!: State;
  readonly rig: MachineRig;
  private readonly recSlots: number[];
  private constructor(rig: MachineRig, recSlots: number[]) {
    this.rig = rig;
    this.recSlots = recSlots;
  }

  static async open(recSlots: number[] = [0], fixture = true): Promise<Stereo> {
    const base = machineSpec('test/sine', 'dn2')!;
    const spec = fixture ? { ...base, sources: [FIXTURE], entry: '_sm_render', noteOn: '_sm_note_on', desc: '_sm_desc' } : base;
    return new Stereo(await MachineRig.open(spec), recSlots);
  }

  private reads(): [number, number][] {
    const d = this.rig.built.data;
    const r: [number, number][] = [
      [d._dv_diag!, 1],
      [d._gs_stamp!, 16],
      [d._gs_seen!, 16],
      [d._gs_ns!, 1],
      [d._gs_cnt!, 32],
      [d._gs_health!, 1],
      [d._gs_rbuf!, 32],
    ];
    for (const v of this.recSlots) for (const [name, stride, size] of STAGE_RECORDS) r.push([d[name]! + stride * v, size]);
    return r;
  }

  private take(b: MachineBlock): void {
    const x = b.extra;
    const rec = new Map<string, (number | null)[]>();
    let k = 7;
    for (const v of this.recSlots) for (const [name] of STAGE_RECORDS) rec.set(`${name}:${v}`, x[k++]!);
    this.last = {
      heartbeat: x[0]![0] ?? 0,
      stamp: x[1]!,
      seen: x[2]!,
      ns: x[3]![0] ?? 0,
      cnt: x[4]!.map((w) => w ?? 0),
      health: x[5]![0] ?? 0,
      rBlock0: x[6]!,
      rec,
    };
  }

  get state(): State {
    return this.last;
  }

  stamp(v: number): number {
    return this.last.stamp[v] ?? 0;
  }

  /** One engine block: every slot in `slots` is called in order (slot 0 first: it counts the block); the slots in `trig` have the note-on edge in it. */
  async play(slots: number[], trig: number[] = []): Promise<Record<number, MachineBlock>> {
    const out: Record<number, MachineBlock> = {};
    for (const v of slots) {
      this.rig.use(v);
      if (trig.includes(v)) this.rig.trigger();
      out[v] = await this.rig.block('friendly', this.reads());
      this.take(out[v]!);
    }
    return out;
  }

  /** The slots get the machine and a note; the edge block is silent, then the first block of the machine (note_on, render). */
  async start(slots: number[], select = 0): Promise<Record<number, MachineBlock>> {
    for (const v of slots) {
      this.rig.select(v);
      this.rig.setParams([['level', select * 256]]);
      this.rig.setNote(60, 100);
    }
    await this.play(slots, slots);
    return this.play(slots);
  }

  fillRecords(v: number, word: number): void {
    const d = this.rig.built.data;
    for (const [name, stride, size] of STAGE_RECORDS) for (let k = 0; k < size; k++) this.rig.poke(nw(d[name]! + stride * v) + k, word);
  }

  record(name: string, v: number): (number | null)[] {
    return this.last.rec.get(`${name}:${v}`)!;
  }

  async close(): Promise<void> {
    await this.rig.close();
  }
}

describe('machine contract 1.2 on the Digitone II', () => {
  it('a stereo machine writes R, scales it and stamps the slot', async () => {
    const s = await Stereo.open();
    try {
      const blocks = await s.start([0]);
      expect(blocks[0]!.returned && blocks[0]!.faults === 0).toBe(true);
      expect(only(blocks[0]!.samples, 0.25)).toBe(true);
      const expected = f32bits(bitsF32(ENGINE_GAIN) * 0.5);
      expect(new Set(s.state.rBlock0)).toEqual(new Set([expected]));
      expect(s.stamp(0)).toBe(s.state.heartbeat);
      expect(s.state.heartbeat).not.toBe(0);
      expect(s.stamp(1)).toBe(0);
      // the stamp expires with the next block, a new one replaces it
      const first = s.stamp(0);
      await s.play([0]);
      expect(s.stamp(0)).toBe(first + 1);
      expect(s.stamp(0)).toBe(s.state.heartbeat);
    } finally {
      await s.close();
    }
  });

  it('a mono machine is unchanged and never stamps', async () => {
    const s = await Stereo.open([0], false);
    try {
      s.rig.setParams([['level', 0x7f00]]);
      s.rig.setNote(60, 100);
      await s.play([0], [0]);
      let b!: MachineBlock;
      for (let k = 0; k < 3; k++) b = (await s.play([0]))[0]!;
      expect(Math.max(...b.samples.map(Math.abs))).toBeGreaterThan(0.1);
      expect(s.state.stamp.map((w) => w ?? 0)).toEqual(zeros(16));
      expect(s.state.ns).toBe(0);
    } finally {
      await s.close();
    }
  });

  it.each([
    ['over-bound', 1],
    ['nan', 2],
  ])('a bad R block plays R = L without a fault and without a stamp: %s', async (_name, select) => {
    const s = await Stereo.open();
    try {
      const blocks = await s.start([0], select);
      expect(blocks[0]!.faults, 'L is fine: the machine is not faulted, R is not used for the block').toBe(0);
      expect(only(blocks[0]!.samples, 0.25)).toBe(true);
      expect(s.stamp(0)).toBe(0);
      // the machine goes on: a good R is stamped again
      s.rig.setParams([['level', 0]]);
      await s.play([0]);
      expect(s.stamp(0)).toBe(s.state.heartbeat);
    } finally {
      await s.close();
    }
  });

  it('the R stage records restart at the note-on block', async () => {
    const s = await Stereo.open([0, 3, 7]);
    try {
      for (const v of [0, 3]) {
        s.rig.select(v);
        s.rig.setParams([['level', 0]]);
        s.rig.setNote(60, 100);
      }
      for (const v of [0, 3, 7]) s.fillRecords(v, NAN);
      await s.play([0, 3], [0, 3]); // the edge block: the machines do not run, nothing is stamped, the records are not touched
      expect(s.stamp(0)).toBe(0);
      expect(s.record('_gs_fo_rec', 0)).toEqual(Array.from({ length: 28 }, () => NAN));
      await s.play([0, 3]); // block 0 of the machines
      for (const v of [0, 3])
        for (const [name, , size] of STAGE_RECORDS) expect(s.record(name, v), `${name} of slot ${v}`).toEqual(restarted(name, size));
      for (const [name, , size] of STAGE_RECORDS)
        expect(s.record(name, 7), "another slot's records are not touched").toEqual(Array.from({ length: size }, () => NAN));
    } finally {
      await s.close();
    }
  });

  it('the R stage records are kept in a running voice and restart after a gap', async () => {
    const s = await Stereo.open();
    try {
      await s.start([0]);
      s.fillRecords(0, 0x3f000000);
      await s.play([0]);
      expect(s.record('_gs_fo_rec', 0), 'a voice that ran in the last block keeps its R history').toEqual(
        Array.from({ length: 28 }, () => 0x3f000000),
      );
      // a block in which the slot is not rendered (a stage without a twin cleared the stamp, a slot over the cap): R restarts from zero
      expect(s.state.cnt[18]).toBe(0);
      s.rig.poke(nw(s.rig.built.data._gs_stamp!), 0);
      await s.play([0]);
      expect(s.record('_gs_fo_rec', 0)).toEqual(zeros(28));
      expect(s.state.cnt[18], 'the restart of a running voice is counted').toBe(1);
    } finally {
      await s.close();
    }
  });

  it('a retrigger of a running slot restarts the R history', async () => {
    const s = await Stereo.open();
    try {
      await s.start([0]);
      await s.play([0]);
      s.fillRecords(0, 0x3f000000);
      await s.play([0], [0]); // the edge block of the new note
      await s.play([0]); // its block 0
      expect(s.record('_gs_fo_rec', 0)).toEqual(zeros(28));
    } finally {
      await s.close();
    }
  });

  it('the cap is eight stereo slots per block, the others play R = L', async () => {
    const s = await Stereo.open();
    try {
      const slots = Array.from({ length: 10 }, (_, k) => k);
      const stamped = () => slots.filter((v) => s.stamp(v) === s.state.heartbeat);
      await s.start(slots);
      expect(stamped(), 'the first eight stereo slots of the block').toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
      expect(s.state.ns).toBe(8);
      await s.play(slots); // the next block counts again from zero
      expect(stamped()).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
      // a slot that stops being stereo frees its place at once: stop slot 2, slot 8 is stamped
      s.rig.use(2);
      s.rig.hw(74 + 2, 0); // the slot's machine type is no longer the machine's: the stock engine renders it
      await s.play(slots);
      expect(stamped()).toEqual([0, 1, 3, 4, 5, 6, 7, 8]);
    } finally {
      await s.close();
    }
  });

  it('every stereo slot is latched, and the cap is counted and published', async () => {
    const s = await Stereo.open();
    try {
      const slots = Array.from({ length: 10 }, (_, k) => k);
      await s.start(slots);
      const seen = (vs: number[]) => vs.map((v) => s.state.seen[v] ?? 0);
      expect(seen(slots), 'stereo at adapter time, stamped or not').toEqual(slots.map(() => s.state.heartbeat));
      expect(seen([10, 11, 12, 13, 14, 15])).toEqual(zeros(6));
      expect(s.state.cnt[17], 'slots 8 and 9 are over the cap').toBe(2);
      expect(s.state.cnt[16]).toBe(0);
      await s.play(slots);
      expect(s.state.health, 'the last block: some slot played R = L, reason cap').toBe(0b1001);
      await s.play(slots.slice(0, 3));
      await s.play(slots.slice(0, 3));
      expect(s.state.health, 'a clean block clears the word').toBe(0);
    } finally {
      await s.close();
    }
  });

  it('a bad R block is counted and raised in the health word', async () => {
    const s = await Stereo.open();
    try {
      await s.start([0], 1);
      expect(s.state.seen[0], 'stereo, though not stamped').toBe(s.state.heartbeat);
      expect(s.state.cnt[16]).toBe(1);
      await s.play([0]);
      expect(s.state.health).toBe(0b0101);
      s.rig.setParams([['level', 0]]);
      await s.play([0]);
      await s.play([0]);
      expect(s.state.health).toBe(0);
    } finally {
      await s.close();
    }
  });

  it('a mono machine leaves the latch, the counters and the health word alone', async () => {
    const s = await Stereo.open([0], false);
    try {
      s.rig.setParams([['level', 0x7f00]]);
      s.rig.setNote(60, 100);
      s.rig.trigger();
      const out = await s.play([0], [0]);
      for (let k = 0; k < 3; k++) await s.play([0]);
      expect(out[0]!.returned).toBe(true);
      expect(s.state.seen.map((w) => w ?? 0)).toEqual(zeros(16));
      expect(s.state.cnt).toEqual(zeros(32));
      expect(s.state.health).toBe(0);
    } finally {
      await s.close();
    }
  });
});
