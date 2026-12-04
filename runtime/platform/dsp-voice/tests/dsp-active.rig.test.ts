/**
 * The per-block bitmap `_dv_active` of the machines service's dispatch code (sdk/dsp/contract/dk_dispatch.inc) on the SHARC-only rig, both devices.
 *
 * The first slot of a block builds it from the registered rows and the slot types; every other slot tests its bit and goes back to the stock renderer when
 * it is clear. The rig sees what firmware cannot show cheaply: which slots the bitmap marks, and that a clear slot does exactly what the full path did for
 * it (the stock renderer, the stage 1 breadcrumb on the Digitakt II), for the none, one, several and removed-row cases.
 */
import { describe, expect, it } from 'vitest';
import {
  ACTIVE,
  DIAG,
  MachineRig,
  STOCK_BP,
  TABLE,
  TYPE_CACHE,
  VOICE_ROW,
  VoiceRig,
  machineSpecs,
  nw,
  stopsAt,
} from '@digi/sharc-rig-kit';

const FREE = 0xffffffff; // a freed row of the registry

/** DT2: track t has two voices; a type of 7 or more that no row names is also marked (its stage 3 breadcrumb is the full path's). */
const dt2Expected = (types: number[], rows: number[]): number => {
  let bits = 0;
  types.forEach((t, track) => {
    if (rows.includes(t) || t >= 7) bits |= 3 << (2 * track);
  });
  return bits >>> 0;
};

/** DN2: one bit (16 + slot) per slot whose type has a row. */
const dn2Expected = (types: number[], rows: number[]): number => {
  let bits = 0;
  types.forEach((t, slot) => {
    if (rows.includes(t)) bits |= 1 << (16 + slot);
  });
  return bits >>> 0;
};

const TYPES = [0, 8, 3, 9, 12, 6, 7, 40, 8, 0, 9, 2, 12, 12, 0, 8]; // 16 tracks or slots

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
    for (const rows of [[8], [8, 9], [8, 9, 12, 40]]) {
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
    const active = await build(r);
    for (const v of [4, 5, 10, 11, 18, 29]) {
      // tracks 2, 5, 9 and 14: types 3, 6, 0, 0 have no row and are below 7
      const out = await r.call(v, { ctx: 'friendly', active, reads: { crumb: [nw(DIAG) + 12, 1] } });
      expect(stopsAt(out, STOCK_BP), `voice ${v}: ${out.halt}`).toBe(true);
      expect(out.reads.crumb![0], `voice ${v}: stage 1 | v << 8`).toBe(1 | (v << 8));
      expect(out.instructions, `voice ${v}`).toBeLessThan(40);
    }
  });

  it('a voice whose bit is set takes the machine path', async () => {
    const r = rig([8, 9]);
    const active = await build(r);
    const out = await r.call(2, { ctx: 'friendly', active, reads: { crumb: [nw(DIAG) + 12, 1] } }); // track 1: type 8
    expect(out.reads.crumb![0]! & 0xff, 'stage 7 (epilogue done) is the last breadcrumb of a registered voice').toBe(7);
  });

  it('writes no breadcrumb when no row is registered', async () => {
    const r = rig([]);
    const out = await r.call(4, { ctx: 'friendly', active: 0, mask: 0, reads: { crumb: [nw(DIAG) + 12, 1] } });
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
    // slot 0 builds the bitmap from the frame's type halfwords (74 + slot)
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
    for (const rows of [[spec.machineType], [spec.machineType, 9], [spec.machineType, 9, 12]]) {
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

  it('a slot whose bit is clear is the stock helper and costs a bit test', async () => {
    const rows = [spec.machineType, 9];
    const r = await open(rows);
    try {
      const active = await build(r);
      r.setActive(active);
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
