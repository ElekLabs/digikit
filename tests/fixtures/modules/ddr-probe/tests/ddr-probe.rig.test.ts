/** test/ddr-probe's DSP routine on the SHARC-only rig: the fill pattern, the read-back, the first wrong address and the four report words. */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { RawRig } from '@digi/sharc-rig-kit';

const MOD = path.resolve(import.meta.dirname, '..');
const REPO = path.resolve(MOD, '../../../..');
const GEN = readFileSync(path.join(MOD, 'build/gen/range-dn2.inc'), 'utf8');
const BASE = Number(/#define DSP_MEMORY_BASE_NW32 (\d+)/.exec(GEN)![1]);
const WORDS = Number(/#define DSP_MEMORY_PAGES (\d+)/.exec(GEN)![1]) * 1024;
const KEY = 0xa5c35a96;
const SLICE = 512;
const BACK = 0xbb0000;
const STACK = 0x20078000;
const STEP = 0x20060000;
const IN = 0x20050000;
const ARGS = 0x20050400;
const PARAMS = 0x20050500;
const u32 = (n: number): number => n >>> 0;

let rig: RawRig;
const word = async (name: string): Promise<number> => (await rig.peekMany([[rig.data[name]! / 4, 1]]))[0]![0]!;
const set = (name: string, v: number): void => rig.poke(rig.data[name]! / 4, v);
/** One block; the report word it stored. */
async function block(): Promise<number> {
  const regs = { M6: 1, M13: 0, I13: BACK, R8: ARGS, R12: PARAMS, L0: 0, L1: 0, L2: 0, MODE1: 0x10000, I6: STACK, I7: STACK };
  const r = await rig.call('_dp_process', regs, { maxSteps: 20000 });
  expect(r.halt).toBe('breakpoint');
  return (await rig.peekMany([[STEP / 4, 1]]))[0]![0]!;
}
const at = async (offset: number): Promise<number | null> => (await rig.peekMany([[BASE + offset, 1]]))[0]![0]!;
const pattern = (offset: number): number => u32((BASE + offset) ^ KEY);

describe('DDR probe routine', () => {
  beforeAll(async () => {
    rig = await RawRig.open({
      objects: [
        {
          text: readFileSync(path.join(MOD, 'src/dsp/ddr_probe.s'), 'utf8'),
          includes: [path.join(REPO, 'sdk/dsp/contract'), path.join(REPO, 'sdk'), path.join(MOD, 'build/gen')],
          base: 0xb90000,
        },
      ],
      externs: { _dk_step: STEP },
      returnSw: BACK,
      dataBase: 0x20080000,
    });
    // dk_fx_in: w_in and w_out point at two blocks
    rig.poke(ARGS / 4, IN);
    rig.poke(ARGS / 4 + 1, IN + 0x100);
    rig.poke(PARAMS / 4, 0); // BAD off
  });
  afterAll(() => rig.close());

  it('fills a slice in each block with the address pattern and starts the read-back at the end of the range', async () => {
    await block();
    expect(await at(0)).toBe(pattern(0));
    expect(await at(SLICE - 1)).toBe(pattern(SLICE - 1));
    expect(await word('_dp_pos')).toBe(SLICE);
    set('_dp_pos', WORDS - 4); // the last, short slice
    await block();
    expect(await at(WORDS - 1)).toBe(pattern(WORDS - 1));
    expect(await at(WORDS), 'nothing past the range is written').toBeNull();
    expect([await word('_dp_pos'), await word('_dp_filled')]).toEqual([0, 1]);
  });

  it('counts the wrong words, keeps the first wrong offset and counts a pass; the four reports carry their tags', async () => {
    rig.poke(BASE + 7, 0x11111111);
    rig.poke(BASE + 9, 0x22222222);
    set('_dp_filled', 1);
    set('_dp_pos', 0);
    for (let i = 10; i < SLICE; i++) rig.poke(BASE + i, pattern(i));
    for (const i of [0, 1, 2, 3, 4, 5, 6, 8]) rig.poke(BASE + i, pattern(i));
    await block();
    expect([await word('_dp_bad'), await word('_dp_first')]).toEqual([2, BASE + 7]);
    set('_dp_pos', WORDS - SLICE);
    for (let i = WORDS - SLICE; i < WORDS; i++) rig.poke(BASE + i, pattern(i));
    set('_dp_turn', 0);
    expect(await block()).toBe(0x10000001);
    // each report block reads the first slice again: the only part of the range this test wrote at the start
    const reports: number[] = [];
    for (let i = 0; i < 3; i++) {
      set('_dp_pos', 0);
      reports.push(await block());
    }
    expect(reports[0], 'the wrong words of both reads of the slice').toBe(0x20000004);
    expect(reports[1]).toBe(u32(0x30000000 | 8));
    expect(reports[2]! >>> 28).toBe(4);
  });

  it('BAD writes one wrong word before each pass after the first, which the read-back counts', async () => {
    rig.poke(PARAMS / 4, 0x3f800000);
    for (let i = 0; i < SLICE * 3; i++) rig.poke(BASE + i, pattern(i));
    set('_dp_filled', 1);
    set('_dp_bad', 0);
    set('_dp_first', 0x7fffffff);
    for (const [passes, wrong] of [[0, 0], [1, 1]] as const) {
      set('_dp_passes', passes);
      set('_dp_pos', 0);
      await block();
      await block(); // the slices of the words 512 to 1535
      await block();
      expect([await word('_dp_bad'), await word('_dp_first')], `after ${passes} passes`).toEqual([wrong, wrong ? BASE + 1234 : 0x7fffffff]);
    }
  });
});
