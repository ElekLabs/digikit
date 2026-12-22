/**
 * The output guard and the latched parameter word of core/dsp-voice for a machine of the SDK contract, on both devices
 * (docs/design/module-sdk.md 5.4, docs/findings/51-pluck-tune-guard.md), on the SHARC-only rig.
 *
 * The module is the NaN fixture of tests/fixtures/modules/dyn-guard-nan (one body for both devices) with its render swapped for a fixture
 * beside it: `nan` (NaN), `clamp` (the block is the first parameter word times 2^-12) or `track` (the block is the source track / 16 and the
 * fixture counts its calls). The guard zeroes a block that is not finite or above 8.0 in magnitude, ends the voice, counts the fault in the row
 * and, after 8 faults in 1500 blocks, disables the type. The adapter clamps the parameter words to the row's declared ranges (0: 0 .. 0x7f00)
 * in a buffer of its own. The guard's word cases are in dsp-guard.rig.test.ts (DT2) and dsp-guard-dispatch.rig.test.ts (DN2).
 */
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { MachineRig, machineSpec, nw, TABLE, type MachineBlock, type MachineSpec } from '@digi/sharc-rig-kit';

const MODULE = 'test/dyn-guard-nan';
const FIX = path.resolve(import.meta.dirname, '../../../../tests/fixtures/modules/dyn-guard-nan/src/dsp');
const DEVICES = ['dt2', 'dn2'] as const;
const DISABLED = TABLE + 4 * 10; // the row's disabled word

function specOf(device: (typeof DEVICES)[number], fixture: string, prefix: string): MachineSpec {
  const base = machineSpec(MODULE, device)!;
  return {
    ...base,
    sources: [path.join(FIX, `${fixture}.s`)],
    entry: `_${prefix}_render`,
    noteOn: `_${prefix}_note_on`,
    desc: `_${prefix}_desc`,
  };
}

/** The fixture's observation words (track.s), read with each block. */
const WATCH = ['notes', 'renders', 'note_track', 'render_track'] as const;

class Contract {
  readonly rig: MachineRig;
  private readonly latch: boolean;
  private constructor(rig: MachineRig, latch: boolean) {
    this.rig = rig;
    this.latch = latch;
  }

  static async open(device: (typeof DEVICES)[number], fixture = 'nan', prefix = 'gn'): Promise<Contract> {
    return new Contract(await MachineRig.open(specOf(device, fixture, prefix)), fixture === 'track');
  }

  get dn2(): boolean {
    return this.rig.device === 'dn2';
  }

  /** One block with the disabled word and (track fixture) the observation words read after it. */
  async block(): Promise<MachineBlock & { disabled: number; seen: Record<string, number> }> {
    const d = this.rig.built.data;
    const reads: [number, number][] = [[DISABLED, 1]];
    if (this.latch) for (const w of WATCH) reads.push([d[`_tk_${w}`]!, 1]);
    const b = await this.rig.block('friendly', reads);
    const seen: Record<string, number> = {};
    if (this.latch) WATCH.forEach((w, k) => (seen[w] = b.extra[k + 1]![0] ?? 0));
    return Object.assign(b, { disabled: b.extra[0]![0] ?? 0, seen });
  }

  /** One note: the block that renders it (DN2: the edge block is silent, the next one renders). */
  async note() {
    this.rig.trigger();
    let b = await this.block();
    if (this.dn2) b = await this.block();
    expect(b.returned).toBe(true);
    return b;
  }
}

const bits = (xs: number[]) => xs.map((x) => Math.fround(x));
const all = (xs: number[], v: number) => xs.every((x) => x === Math.fround(v));

describe.each(DEVICES)('the contract guard on %s', (device) => {
  it('a NaN block is zeroed and counted', async () => {
    const c = await Contract.open(device);
    try {
      let b = await c.note();
      expect(b.faults).toBe(1);
      expect(all(b.samples, 0)).toBe(true);
      b = await c.note(); // the voice ended: the next note starts again and faults again
      expect(b.faults).toBe(2);
    } finally {
      await c.rig.close();
    }
  });

  it('the type is disabled after eight faults', async () => {
    const c = await Contract.open(device);
    try {
      for (let k = 0; k < 8; k++) expect((await c.note()).faults).toBe(k + 1);
      const b = await c.note(); // a disabled type is not called: silence, no new fault
      expect(b.disabled).toBe(c.rig.spec.machineType);
      expect(b.faults).toBe(8);
      expect(all(b.samples, 0)).toBe(true);
    } finally {
      await c.rig.close();
    }
  });

  it('a parameter beyond the range is clamped before the module', async () => {
    const c = await Contract.open(device, 'clamp', 'cp');
    try {
      c.rig.setParam('nan_alpha', 0xffff);
      const b = await c.note();
      expect(b.faults).toBe(0);
      expect(bits(b.samples)).toEqual(bits(b.samples.map(() => 0x7f00 * 2 ** -12))); // 0xffff reached the module as 0x7f00
    } finally {
      await c.rig.close();
    }
  });

  // every track on DT2, whose knobs go through a mask of their own; the first and the last on DN2
  it.each(device === 'dt2' ? Array.from({ length: 16 }, (_, track) => track) : [0, 15])('a machine hears its own knob on track %i', async (track) => {
    const c = await Contract.open(device, 'clamp', 'cp');
    const word = (t: number) => 0x100 * (t + 1); // a different word on every track: a wrong track's knob shows
    try {
      for (let t = 0; t < 16; t++) {
        c.rig.use(t);
        c.rig.setParam('nan_alpha', word(t));
      }
      c.rig.select(track);
      c.rig.setParam('nan_alpha', word(track));
      const b = await c.note();
      expect(b.faults).toBe(0);
      expect(bits(b.samples)).toEqual(bits(b.samples.map(() => word(track) * 2 ** -12)));
    } finally {
      await c.rig.close();
    }
  });

  it('a declared wider range lets it through to the guard', async () => {
    const c = await Contract.open(device, 'clamp', 'cp');
    try {
      const knob = c.rig.spec.params.find((p) => p.id === 'nan_alpha')!.knob;
      c.rig.poke(nw(TABLE) + 2 + knob, (0xffff << 16) >>> 0);
      c.rig.setParam('nan_alpha', 0xffff);
      const b = await c.note();
      expect(b.faults, '0xffff * 2^-12 = 16.0 is above the bound').toBe(1);
      expect(all(b.samples, 0)).toBe(true);
    } finally {
      await c.rig.close();
    }
  });

  it('the latched word uses the actual note_on, the clamp and the retrigger', async () => {
    const c = await Contract.open(device, 'clamp', 'cp');
    try {
      const r = c.rig;
      r.poke(nw(TABLE) + 22, 1); // latch parameter word 0
      r.setParam('nan_alpha', 0x1000);
      r.trigger();
      if (device === 'dn2') {
        const edge = await c.block();
        expect(all(edge.samples, 0)).toBe(true);
        // the effective trigger value arrives after the silent edge, as it may for a p-lock: the snapshot is taken at the actual callback
        r.setParam('nan_alpha', 0xffff);
      }
      const b = await c.block();
      const expected = (device === 'dn2' ? 0x7f00 : 0x1000) * 2 ** -12;
      expect(b.returned && b.contextBad.length === 0 && b.faults === 0).toBe(true);
      expect(all(b.samples, expected)).toBe(true);
      r.setParam('nan_alpha', 0x2000);
      expect(all((await c.block()).samples, expected)).toBe(true);
      expect(all((await c.note()).samples, 2)).toBe(true); // the retrigger takes the new word, 0x2000 * 2^-12
    } finally {
      await c.rig.close();
    }
  });

  it('the latched word is private to the physical voice slot', async () => {
    const c = await Contract.open(device, 'clamp', 'cp');
    try {
      const r = c.rig;
      r.poke(nw(TABLE) + 22, 1);
      for (const [slot, value] of [
        [3, 0x1000],
        [5, 0x2000],
      ] as const) {
        r.select(slot);
        if (device === 'dn2') r.setOwner(7); // overlap from the same source track, distinct slots
        r.setParam('nan_alpha', value);
        expect(all((await c.note()).samples, value * 2 ** -12)).toBe(true);
      }
      r.use(3);
      r.setParam('nan_alpha', 0x3000);
      expect(all((await c.block()).samples, 1)).toBe(true);
      r.use(5);
      expect(all((await c.block()).samples, 2)).toBe(true);
    } finally {
      await c.rig.close();
    }
  });
});

describe('the source track of a contract machine', () => {
  it('on DN2 latches at the delayed note_on and the retrigger', async () => {
    const c = await Contract.open('dn2', 'track', 'tk');
    try {
      const r = c.rig;
      r.select(3); // physical voice 3, with an independently assigned source track
      r.setOwner(7);
      r.trigger();
      const edge = await c.block();
      expect(edge.returned && all(edge.samples, 0)).toBe(true);
      expect([edge.seen.notes, edge.seen.renders]).toEqual([0, 0]);
      r.setOwner(11); // the owner is read at the actual note_on, after the edge block
      let b = await c.block();
      expect(b.returned && b.contextBad.length === 0 && b.faults === 0).toBe(true);
      expect(all(b.samples, 11 / 16)).toBe(true);
      expect([b.seen.note_track, b.seen.render_track]).toEqual([11, 11]);
      r.setOwner(0xffff); // no edge: the latched owner is kept, even if the current one is invalid
      b = await c.block();
      expect(b.returned && all(b.samples, 11 / 16)).toBe(true);
      expect([b.seen.notes, b.seen.renders]).toEqual([1, 2]);
      r.setOwner(15);
      b = await c.note();
      expect(all(b.samples, 15 / 16)).toBe(true);
      expect([b.seen.notes, b.seen.renders, b.seen.note_track, b.seen.render_track]).toEqual([2, 3, 15, 15]);
    } finally {
      await c.rig.close();
    }
  });

  it.each([16, 17, 0x7fff, 0x8000, 0xffff])('on DN2 an invalid owner %i ends only the slot, without callbacks', async (owner) => {
    const c = await Contract.open('dn2', 'track', 'tk');
    try {
      const r = c.rig;
      r.select(3);
      r.setOwner(owner);
      for (let k = 0; k < 9; k++) {
        // would disable a type if treated as a module fault
        const b = await c.note();
        expect(b.returned && b.contextBad.length === 0 && b.faults === 0).toBe(true);
        expect(all(b.samples, 0)).toBe(true);
      }
      r.setOwner(4); // changing the owner without a new edge cannot revive the ended slot
      let b = await c.block();
      expect(all(b.samples, 0)).toBe(true);
      expect([b.seen.notes, b.seen.renders]).toEqual([0, 0]);
      expect(b.disabled, 'the type is not disabled').toBe(0);
      r.select(5);
      r.setOwner(9);
      expect(all((await c.note()).samples, 9 / 16)).toBe(true);
      r.use(3);
      r.setOwner(2);
      b = await c.note();
      expect(all(b.samples, 2 / 16)).toBe(true);
      expect([b.seen.notes, b.seen.renders]).toEqual([2, 2]);
    } finally {
      await c.rig.close();
    }
  });

  it.each([0, 3, 15])('on DT2 is the actual track: %i', async (track) => {
    const c = await Contract.open('dt2', 'track', 'tk');
    try {
      c.rig.select(track);
      const b = await c.note();
      expect(b.returned && b.contextBad.length === 0 && b.faults === 0).toBe(true);
      expect(all(b.samples, track / 16)).toBe(true);
      expect([b.seen.note_track, b.seen.render_track]).toEqual([track, track]);
      expect(all((await c.block()).samples, track / 16)).toBe(true);
    } finally {
      await c.rig.close();
    }
  });
});
