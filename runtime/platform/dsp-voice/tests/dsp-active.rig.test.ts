/**
 * The per-block bitmap `_dv_active` (sdk/dsp/contract/dk_dispatch.inc) and the block hook `_dv_block` of core/dsp-voice that builds it, on the SHARC-only rig, both devices.
 *
 * The block hook runs once per block, after the last write of the type words and before the first voice (the rigs run it before every measured call, as the frame
 * consumer's hook does); every slot tests its bit and goes back to the stock renderer when it is clear. The rig sees what firmware cannot show cheaply: which slots the
 * bitmap marks, that a clear slot does exactly what the full path did for it (the stock renderer, the stage 1 breadcrumb on the Digitakt II), for the none, one,
 * several and removed-row cases, and that the hook itself keeps every register but the three the firmware loads next (R4, R8, R12) and ends at the displaced
 * instruction's tail.
 */
import { describe, expect, it } from 'vitest';
import {
  ACTIVE,
  BLOCK_BP,
  DIAG,
  MASK,
  MachineRig,
  STOCK_BP,
  TABLE,
  VOICE_ROW,
  VoiceRig,
  blockHookStateFailures,
  machineSpecs,
  nw,
  stopsAt,
  w2f,
} from '@digi/sharc-rig-kit';

const FREE = 0xffffffff; // a freed row of the registry

/** The mask holds bit min(type, 31): a row of 31 or more names every type from 31 up. */
const inMask = (rows: number[], t: number): boolean => rows.some((r) => Math.min(r, 31) === Math.min(t, 31));

/** DT2: track t has two voices; a type of 7 or more that no row names is also marked (its stage 3 breadcrumb is the full path's). */
const dt2Expected = (types: number[], rows: number[]): number => {
  let bits = 0;
  types.forEach((t, track) => {
    if (inMask(rows, t) || t >= 7) bits |= 3 << (2 * track);
  });
  return bits >>> 0;
};

/** DN2: one bit (16 + slot) per slot whose type has a row. */
const dn2Expected = (types: number[], rows: number[]): number => {
  let bits = 0;
  types.forEach((t, slot) => {
    if (inMask(rows, t)) bits |= 1 << (16 + slot);
  });
  return bits >>> 0;
};

const TYPES = [0, 8, 3, 9, 12, 6, 7, 40, 8, 0, 9, 30, 12, 31, 0, 8]; // 16 tracks or slots: 0, 6, 7, 30, 31 and above 31 among them

describe('_dv_active on the Digitakt II', () => {
  const rig = (rows: number[]): VoiceRig => {
    const r = VoiceRig.sine();
    rows.forEach((t, k) => r.dm.set(nw(TABLE) + k * VOICE_ROW, t));
    r.dm.set(nw(TABLE) + rows.length * VOICE_ROW, 0);
    rows.forEach((_, k) => r.dm.set(nw(TABLE) + k * VOICE_ROW + 1, r.dm.get(nw(TABLE) + 1) ?? 0));
    TYPES.forEach((t, track) => r.setType(track, t));
    return r;
  };
  const build = async (r: VoiceRig): Promise<number> => {
    const out = await r.call(0, { ctx: 'friendly', reads: { active: [nw(ACTIVE), 1] } });
    return out.reads.active![0]! >>> 0;
  };

  it('marks the voices of exactly the tracks with a row, or of a type of 7 or more', async () => {
    for (const rows of [[8], [8, 9], [8, 9, 12, 40], [8, 31], [8, 30]]) {
      expect(await build(rig(rows)), `rows ${rows}`).toBe(dt2Expected(TYPES, rows));
    }
  });

  it('follows a row that is freed between blocks', async () => {
    const r = rig([8, 9]);
    expect(await build(r)).toBe(dt2Expected(TYPES, [8, 9]));
    r.dm.set(nw(TABLE) + VOICE_ROW, FREE);
    r.dm.set(nw(TABLE) + 2 * VOICE_ROW, 0);
    expect(await build(r)).toBe(dt2Expected(TYPES, [8]));
  });

  it('a voice whose bit is clear is the stock renderer plus the stage 1 breadcrumb', async () => {
    const r = rig([8, 9]);
    for (const v of [4, 5, 10, 11, 18, 29]) {
      // tracks 2, 5, 9 and 14: types 3, 6, 0, 0 have no row and are below 7
      const out = await r.call(v, { ctx: 'friendly', reads: { crumb: [nw(DIAG) + 12, 1] } });
      expect(stopsAt(out, STOCK_BP), `voice ${v}: ${out.halt}`).toBe(true);
      expect(out.reads.crumb![0], `voice ${v}: stage 1 | v << 8`).toBe(1 | (v << 8));
      expect(out.instructions, `voice ${v}`).toBeLessThan(40);
    }
  });

  it('a voice whose bit is set takes the machine path', async () => {
    const r = rig([8, 9]);
    const out = await r.call(2, { ctx: 'friendly', reads: { crumb: [nw(DIAG) + 12, 1] } }); // track 1: type 8
    expect(out.reads.crumb![0]! & 0xff, 'stage 7 (epilogue done) is the last breadcrumb of a registered voice').toBe(7);
  });

  it('a track whose type changes between blocks takes the new path on the next block', async () => {
    const r = rig([8, 9]);
    const crumb = { crumb: [nw(DIAG) + 12, 1] as [number, number] };
    // track 2 (voices 4 and 5) holds type 3: no row, the stock renderer
    let out = await r.call(4, { ctx: 'friendly', reads: crumb });
    expect(stopsAt(out, STOCK_BP), out.halt).toBe(true);
    // the type becomes the registered 8 before the next block: the block hook of that block marks it and voice 4 runs the machine
    r.setType(2, 8);
    out = await r.call(4, { ctx: 'friendly', reads: crumb });
    expect(out.reads.crumb![0]! & 0xff, 'the machine path ran').toBe(7);
    // and back to a stock type
    r.setType(2, 3);
    out = await r.call(4, { ctx: 'friendly', reads: crumb });
    expect(stopsAt(out, STOCK_BP), out.halt).toBe(true);
    expect(out.reads.crumb![0]).toBe(1 | (4 << 8));
  });

  it('writes no breadcrumb when no row is registered', async () => {
    const r = rig([]);
    const out = await r.call(4, { ctx: 'friendly', reads: { crumb: [nw(DIAG) + 12, 1] } });
    expect(stopsAt(out, STOCK_BP), out.halt).toBe(true);
    expect(out.reads.crumb![0]).toBe(0);
  });
});

describe('_dv_active on the Digitone II', () => {
  const spec = machineSpecs().find((s) => s.device === 'dn2' && s.noteOn !== null)!;
  const open = async (rows: number[]): Promise<MachineRig> => {
    const r = await MachineRig.open(spec);
    rows.forEach((t, k) => r.poke(nw(TABLE) + k * VOICE_ROW, t));
    r.poke(nw(TABLE) + rows.length * VOICE_ROW, 0);
    // the block hook builds the bitmap from the frame's type halfwords (74 + slot)
    const types = TYPES.map((t) => (t === 8 ? spec.machineType : t));
    types.forEach((t, slot) => r.hw(74 + slot, t));
    return r;
  };
  const types = TYPES.map((t) => (t === 8 ? spec.machineType : t));
  const build = async (r: MachineRig): Promise<number> => {
    r.use(0);
    const out = await r.block('friendly', [[r.built.data._dv_active!, 1]]);
    return out.extra[0]![0]! >>> 0;
  };

  it('marks exactly the slots whose type has a row', async () => {
    for (const rows of [[spec.machineType], [spec.machineType, 9], [spec.machineType, 9, 12], [spec.machineType, 31], [spec.machineType, 30]]) {
      const r = await open(rows);
      try {
        expect(await build(r), `rows ${rows}`).toBe(dn2Expected(types, rows));
      } finally {
        await r.close();
      }
    }
  });

  it('follows a row that is freed between blocks', async () => {
    const rows = [spec.machineType, 9];
    const r = await open(rows);
    try {
      expect(await build(r)).toBe(dn2Expected(types, rows));
      r.poke(nw(TABLE) + VOICE_ROW, FREE);
      r.poke(nw(TABLE) + 2 * VOICE_ROW, 0);
      expect(await build(r)).toBe(dn2Expected(types, [spec.machineType]));
    } finally {
      await r.close();
    }
  });

  it('a slot whose type changes between blocks takes the new path on the next block', async () => {
    const r = await open([spec.machineType]);
    try {
      // slot 2 holds type 3 (no row): the stock helper leaves the poisoned output block untouched
      r.use(2);
      let out = await r.block('friendly');
      expect(out.finalPc).toBe(STOCK_BP);
      expect(out.samples.every((x) => (x >>> 0) === 0xffffffff || Number.isNaN(x))).toBe(true);
      // the type becomes the registered one before the next block: the block hook marks it and slot 2 runs the machine (its edge block is silent, not poisoned)
      r.select(2);
      r.trigger();
      r.use(2);
      out = await r.block('friendly');
      expect(out.instructions).toBeGreaterThan(100);
      expect(out.samples.every((x) => w2f(x) === 0), 'the machine path ran: a silent edge block').toBe(true);
    } finally {
      await r.close();
    }
  });

  it('a slot whose bit is clear is the stock helper and costs a bit test', async () => {
    const rows = [spec.machineType, 9];
    const r = await open(rows);
    try {
      for (const slot of [2, 5, 9, 11, 14]) {
        r.use(slot);
        const out = await r.block('friendly');
        expect(out.finalPc, `slot ${slot}`).toBe(STOCK_BP);
        expect(out.instructions, `slot ${slot}`).toBeLessThan(40);
      }
    } finally {
      await r.close();
    }
  });
});

/**
 * The registers the block hook must keep: the firmware loads R4, R8 and R12 right after the site, so they are dead; ASTAT's flags are dead too, and
 * the rigs check the rest of ASTAT, MODE1 and the stack depths on every run of the hook (`blockHookStateFailures`).
 */
const kept = (given: Record<string, number>, left: Record<string, number>): string[] =>
  Object.keys(given)
    .filter((n) => !['R4', 'R8', 'R12', 'ASTATX'].includes(n))
    .filter((n) => (left[n]! >>> 0) !== (given[n]! >>> 0));

describe('the block hook _dv_block on the Digitakt II', () => {
  const rows = (r: VoiceRig, types: number[]): void => {
    types.forEach((t, k) => r.dm.set(nw(TABLE) + k * VOICE_ROW, t));
    r.dm.set(nw(TABLE) + types.length * VOICE_ROW, 0);
  };

  it('keeps every register but R4, R8 and R12, and ends at the displaced instruction`s tail', async () => {
    const r = VoiceRig.sine();
    rows(r, [8, 9]);
    TYPES.forEach((t, track) => r.setType(track, t));
    const out = await r.blockStart();
    expect(stopsAt(out, BLOCK_BP), `${out.halt} at ${out.finalPc}`).toBe(true);
    expect(kept(out.in, out.regs)).toEqual([]);
    expect(blockHookStateFailures(out.in, out)).toEqual([]);
    expect(out.stacks!.in).toEqual(out.stacks!.out);
    expect(out.reads.active![0]! >>> 0).toBe(dt2Expected(TYPES, [8, 9]));
    expect(out.reads.mask![0]! >>> 0).toBe(((1 << 8) | (1 << 9)) >>> 0);
  });

  it('keeps them with no row too, and builds no bitmap', async () => {
    const r = VoiceRig.sine();
    rows(r, []);
    r.dm.set(nw(ACTIVE), 0x1234);
    const out = await r.blockStart();
    expect(stopsAt(out, BLOCK_BP)).toBe(true);
    expect(kept(out.in, out.regs)).toEqual([]);
    expect(out.reads.mask![0]).toBe(0);
    expect(out.reads.active![0], 'no row: nothing reads the bitmap, so it is not written').toBe(0x1234);
  });

  it('without a dispatch service (slot 0 clear) leaves the registers, zeroes the mask and costs a few instructions', async () => {
    const r = VoiceRig.sine();
    rows(r, [8]);
    r.setSlot(0, 0);
    r.dm.set(nw(MASK), 0x300); // a mask left by an earlier service
    const out = await r.blockStart();
    expect(stopsAt(out, BLOCK_BP)).toBe(true);
    expect(kept(out.in, out.regs)).toEqual([]);
    expect(out.reads.mask![0], 'a service installed mid-block never sees a stale pair').toBe(0);
    expect(out.instructions).toBeLessThanOrEqual(5);
  });

  it('costs at most 25 instructions beyond the mask scan and the bitmap build', async () => {
    const r = VoiceRig.sine();
    rows(r, []);
    const out = await r.blockStart();
    // no row: the slot test, the four saves and the restores, the end of the scan and the mask store (the scan of a zero row is 4 of them)
    expect(out.instructions).toBeLessThanOrEqual(25);
  });
});

describe('the block hook _dv_block on the Digitone II', () => {
  const spec = machineSpecs().find((s) => s.device === 'dn2' && s.noteOn !== null)!;
  const open = async (rowTypes: number[]): Promise<MachineRig> => {
    const r = await MachineRig.open(spec);
    rowTypes.forEach((t, k) => r.poke(nw(TABLE) + k * VOICE_ROW, t));
    r.poke(nw(TABLE) + rowTypes.length * VOICE_ROW, 0);
    TYPES.forEach((t, slot) => r.hw(74 + slot, t === 8 ? spec.machineType : t));
    return r;
  };

  it('keeps every register but R4, R8 and R12, and ends at the displaced instruction`s tail', async () => {
    const r = await open([spec.machineType, 9]);
    try {
      const out = await r.blockStart();
      expect(out.finalPc, out.halt).toBe(BLOCK_BP);
      expect(kept(out.in, out.regs)).toEqual([]);
      expect(blockHookStateFailures(out.in, out)).toEqual([]);
      expect(out.stacks!.in).toEqual(out.stacks!.out);
      expect(out.active).toBe(dn2Expected(TYPES.map((t) => (t === 8 ? spec.machineType : t)), [spec.machineType, 9]));
    } finally {
      await r.close();
    }
  });

  it('keeps them with no row, and costs at most 25 instructions beyond the mask scan and the bitmap build', async () => {
    const r = await open([]);
    try {
      const out = await r.blockStart();
      expect(out.finalPc).toBe(BLOCK_BP);
      expect(kept(out.in, out.regs)).toEqual([]);
      expect(out.mask).toBe(0);
      expect(out.instructions).toBeLessThanOrEqual(25);
    } finally {
      await r.close();
    }
  });

  it('without a dispatch service (slot 0 clear) zeroes the mask and costs a few instructions', async () => {
    const r = await open([spec.machineType]);
    try {
      r.setSlot(0, 0);
      r.poke(r.built.data._dv_mask! / 4, 0x300);
      const out = await r.blockStart();
      expect(out.finalPc).toBe(BLOCK_BP);
      expect(kept(out.in, out.regs)).toEqual([]);
      expect(out.mask).toBe(0);
      expect(out.instructions).toBeLessThanOrEqual(5);
    } finally {
      await r.close();
    }
  });
});
