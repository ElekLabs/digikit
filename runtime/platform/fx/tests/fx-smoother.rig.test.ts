/**
 * The smoother of the effect knobs and MIX (services/fx/dks/dsp/fx-smooth.inc) on the SHARC-only rig, for each device with effects: the contract of the
 * words of a row that a module and the blends get, block by block.
 */
import { describe, expect, it } from 'vitest';
import {
  BLOCKS_BEFORE,
  CONTROL,
  FxRig,
  MIX,
  P0,
  PyRandom,
  ROUTE_SEND,
  f2w,
  w2f,
  type FxBlock,
  type Row,
} from '@digi/sharc-rig-kit';
import { AMOUNTS, EFFECTS, clean, f32, load } from './fx-send-model.ts';

const DEVICES = ['dt2', 'dn2'] as const;
/** The step of one block: 1 - exp(-32 / (48000 * 0.022)), as float32 (DK_SMOOTH_A). */
const A = w2f(0x3cf484d5);
const DC = Array<number>(64).fill(1);
const WORDS = { pc: '_te_words', state: '_te_state_a' };
const HALF = { pc: '_te_half', state: '_te_state_a' };

const rigs =
  (row: Partial<Row> & { pc: string; state: string }, fn: (rig: FxRig) => Promise<void>, device: 'dt2' | 'dn2') =>
  async () => {
    const rig = await FxRig.open([row], { sources: EFFECTS, device });
    try {
      await fn(rig);
    } finally {
      await rig.close();
    }
  };

/** Word K (p0 to p7 as 0 to 7, MIX as 9) of what the smoother holds for row 0: the words the module and the blends get. */
const held = async (rig: FxRig, k: number): Promise<number> => w2f((await rig.peek(rig.built.data._fxsm! + 4 * k))[0] ?? 0);

const set = (rig: FxRig, j: number, x: number): void => rig.setRowWord(0, P0 + j, f2w(x));

/** A block of the hook that ran the effect without a fault (a fault would clear the row, and the next block would jump). */
async function run(rig: FxRig, ctx?: 'friendly'): Promise<FxBlock> {
  const b = await rig.block(DC, ctx);
  clean(b);
  expect(b.faults[0]).toBe(0);
  return b;
}

async function blocks(rig: FxRig, n: number): Promise<void> {
  for (let i = 0; i < n; i++) await run(rig, 'friendly');
}

/** The blocks until word K is exactly WANT, at most LIMIT. */
async function arrival(rig: FxRig, k: number, want: number, limit = 600): Promise<number> {
  for (let n = 1; n <= limit; n++) {
    await blocks(rig, 1);
    if (Object.is(await held(rig, k), want)) return n;
  }
  throw new Error(`word ${k} is ${await held(rig, k)} after ${limit} blocks, not ${want}`);
}

describe.each(DEVICES)('the smoother of the effect knobs (%s)', (device) => {
  const rest = { ...WORDS, params: [0, 1, -4, 0.25, 0, 0, 0, 0].map(f2w) };

  it(
    'the first block of a row has its words bit for bit, and the module gets them',
    rigs(
      rest,
      async (rig) => {
        const b = await run(rig);
        expect(b.scratch.slice(0, 8)).toEqual([0, 1, -4, 0.25, 0, 0, 0, 0]);
        expect(await held(rig, 9), 'MIX').toBe(1);
      },
      device,
    ),
  );

  it(
    'a turn glides: one pole, 63 % after 33 blocks (22 ms), then exactly the target',
    rigs(
      rest,
      async (rig) => {
        await blocks(rig, 2);
        set(rig, 0, 1);
        const first = await run(rig);
        expect(first.scratch[0]).toBe(f32(A));
        await blocks(rig, 32);
        expect(await held(rig, 0)).toBeCloseTo(1 - (1 - A) ** 33, 4);
        expect(await held(rig, 0)).toBeGreaterThan(0.62);
        const n = await arrival(rig, 0, 1);
        expect(33 + n, 'the arrival, about 280 blocks (0.19 s)').toBeLessThan(300);
        expect(await held(rig, 2), 'another word stays').toBe(-4);
      },
      device,
    ),
  );

  it(
    'arrives exactly in a narrow range far from zero, where float32 has few steps between the ends',
    rigs(
      HALF,
      async (rig) => {
        set(rig, 0, 1000);
        await blocks(rig, 2);
        set(rig, 0, f32(1000.001));
        await arrival(rig, 0, f32(1000.001));
      },
      device,
    ),
  );

  it.each([
    ['a tiny range', 0, 1e-20],
    ['a huge range', 0, 1e30],
    ['a huge range down to exactly zero', 1e30, 0],
    ['a tiny value down to exactly zero', 1e-20, 0],
  ])(
    'arrives exactly in %s',
    async (_name, from, to) => {
      await rigs(
        HALF,
        async (rig) => {
          set(rig, 0, from);
          await blocks(rig, 2);
          set(rig, 0, to);
          await blocks(rig, 1);
          expect(await held(rig, 0), 'one block is not the arrival').not.toBe(f32(to));
          await arrival(rig, 0, f32(to));
        },
        device,
      )();
    },
  );

  it(
    'another control word jumps: every word is at its target in one block',
    rigs(
      rest,
      async (rig) => {
        await blocks(rig, 2);
        set(rig, 0, 1);
        rig.setRowWord(0, MIX, f2w(0.5));
        rig.setRowWord(0, CONTROL, 1 << 8);
        await blocks(rig, 1);
        expect([await held(rig, 0), await held(rig, 9)]).toEqual([1, 0.5]);
        set(rig, 0, 0);
        await blocks(rig, 1);
        expect(await held(rig, 0), 'the same control word glides again').toBeCloseTo(1 - A, 5);
      },
      device,
    ),
  );

  it(
    'a stepped knob jumps and the others glide',
    rigs(
      rest,
      async (rig) => {
        rig.setRowWord(0, CONTROL, 1 << 8 | 0b10);
        await blocks(rig, 2);
        set(rig, 0, 1);
        set(rig, 1, 3);
        await blocks(rig, 1);
        expect([await held(rig, 0), await held(rig, 1)]).toEqual([f32(A), 3]);
      },
      device,
    ),
  );

  it(
    'a switch-off and on jumps to what was set meanwhile',
    rigs(
      rest,
      async (rig) => {
        await blocks(rig, 2);
        rig.setEnabled(0, false);
        await blocks(rig, 2);
        set(rig, 0, 1);
        rig.setRowWord(0, MIX, f2w(0.25));
        rig.setEnabled(0, true);
        await blocks(rig, 1);
        expect([await held(rig, 0), await held(rig, 9)]).toEqual([1, 0.25]);
      },
      device,
    ),
  );

  it('gives the same words and output from every start, after any count of blocks', async () => {
    // a turn in the first block's state, then a glide: what a start gives the module and the blend
    const play = async (rig: FxRig): Promise<number[]> => {
      const seen: number[] = [];
      for (let n = 0; n < 6; n++) {
        if (n === 2) {
          set(rig, 0, 1);
          rig.setRowWord(0, MIX, f2w(0.5));
        }
        const b = await run(rig, 'friendly');
        seen.push(...b.master, await held(rig, 0), await held(rig, 9));
      }
      return seen;
    };
    const fresh = () => {
      set(rig, 0, 0);
      rig.setRowWord(0, MIX, f2w(1));
    };
    const rig = await FxRig.open([{ ...HALF }], { sources: EFFECTS, device });
    const other = await FxRig.open([{ ...HALF }], { sources: EFFECTS, device, blocksBefore: BLOCKS_BEFORE });
    try {
      const first = await play(rig);
      // switched off in the middle of the glide
      rig.setEnabled(0, false);
      await blocks(rig, 1);
      fresh();
      rig.setEnabled(0, true);
      expect(await play(rig), 'after off and on').toEqual(first);
      // the smoother's state holds the words of an earlier effect
      const rng = new PyRandom(1);
      for (let k = 0; k < 24; k++) other.poke(other.built.data._fxsm! / 4 + k, rng.randRange(0, 2 ** 31));
      expect(await play(other), 'over other words in memory').toEqual(first);
    } finally {
      await rig.close();
      await other.close();
    }
  });

  // _te_half on a DC of 1: dry 1, wet 0.5, so the master is 1 - 0.5 w for the weight w of the sample
  it(
    'a MIX turn is a ramp over the samples of the block, on the master',
    rigs(
      HALF,
      async (rig) => {
        await blocks(rig, 2);
        rig.setRowWord(0, MIX, f2w(0));
        const b = await run(rig);
        const end = await held(rig, 9);
        expect(end).toBeCloseTo(1 - A, 5);
        for (let k = 0; k < 32; k++) {
          const w = 1 + ((end - 1) * (k + 1)) / 32;
          expect(b.master[k]).toBeCloseTo(1 - 0.5 * w, 5);
          expect(b.master[32 + k]).toBe(b.master[k]);
        }
        const next = await run(rig);
        expect(Math.abs(next.master[0]! - b.master[31]!)).toBeLessThan(1e-3);
        await arrival(rig, 9, 0);
        await blocks(rig, 1);
        expect((await run(rig)).master).toEqual(DC);
      },
      device,
    ),
  );

  it(
    'a MIX turn is a ramp over the samples of the block, on the send return',
    rigs(
      { ...HALF, route: ROUTE_SEND, amounts: AMOUNTS },
      async (rig) => {
        load(rig);
        // the hook adds to the return, so each block starts from a silent one
        const ret = async () => {
          rig.setReturn(Array<number>(64).fill(0));
          const b = await rig.sendBlock();
          clean(b);
          return b;
        };
        for (let i = 0; i < 3; i++) await ret();
        const still = await ret();
        rig.setRowWord(0, MIX, f2w(0));
        const moved = await ret();
        const end = await held(rig, 9);
        expect(end).toBeCloseTo(1 - A, 5);
        // the return adds wet * w; the bus is the same in both blocks, so the ratio is the weight
        for (let k = 0; k < 64; k++) {
          const w = 1 + ((end - 1) * ((k % 32) + 1)) / 32;
          expect(moved.ret[k]).toBeCloseTo(still.ret[k]! * w, 5);
        }
      },
      device,
    ),
  );
});
