/**
 * The pair gate the block hook `_dv_block` sets on the Digitakt II (docs/findings/112), on the SHARC-only rig.
 *
 * The stock note start writes 0 to the gate of a track that plays one of our machines (word +0xd8 of the even voice's param record) and the stock pan stage reads it before our
 * machine has rendered. The hook runs after the note start and before the voices: it sets gate 1 on every track whose type is a registered row with DK_ROW_STEREO in its state
 * word that is not disabled (word 10 is not its type), for all 16 tracks, and leaves the gate of every other track as it was (a stock machine's 1, a mono machine's 0). The dispatch code sets the bit (dsp-stereo-pair-machine).
 */
import { describe, expect, it } from 'vitest';
import { BLOCK_BP, BLOCK_REGS, TABLE, VOICE_ROW, VoiceRig, blockHookStateFailures, nw, stopsAt } from '@digi/sharc-rig-kit';
import { ROW_STATE, ROW_STEREO } from './row-state.ts';

// DT2 1.17 param record base 0x2506ec, 0xdc bytes a voice, the gate at +0xd8 of the even voice of the track
const gateAddress = (track: number) => 0x2506ec + 0xdc * 2 * track + 0xd8;
const STEREO = 40; // a registered stereo machine's type
const MONO = 9; // a registered mono machine's type
const STOCK = 3; // a stock machine's type: no row

const all = (v: number): number[] => Array.from({ length: 16 }, () => v);
const gates = Object.fromEntries(Array.from({ length: 16 }, (_, t) => [`g${t}`, [nw(gateAddress(t)), 1] as [number, number]]));

/** The rig with rows `[type, state word]`, one type per track, and the gates the stock note start left: 1 for a stock track, 0 for ours. */
function rig(rows: [number, number][], types: number[]): VoiceRig {
  const r = VoiceRig.sine();
  rows.forEach(([t, state], k) => {
    r.dm.set(nw(TABLE) + k * VOICE_ROW, t);
    r.poke(nw(TABLE) + k * VOICE_ROW + ROW_STATE, state);
  });
  r.dm.set(nw(TABLE) + rows.length * VOICE_ROW, 0);
  types.forEach((t, track) => {
    r.setType(track, t);
    r.poke(nw(gateAddress(track)), t === STOCK ? 1 : 0);
  });
  return r;
}

async function after(r: VoiceRig): Promise<number[]> {
  const regs = { L5: 0x50 }; // the hook uses I5 and L5 around its gate loop
  const out = await r.blockStart({ reads: gates, regs, readRegs: [...Object.keys(BLOCK_REGS), 'L5'] });
  expect(stopsAt(out, BLOCK_BP), `${out.halt}`).toBe(true);
  expect(blockHookStateFailures(out.in, out)).toEqual([]);
  for (const reg of ['R3', 'R5', 'I4', 'I5', 'L4', 'L5']) expect(out.regs[reg], `${reg} is as the firmware left it`).toBe(out.in[reg]);
  return Array.from({ length: 16 }, (_, t) => out.reads[`g${t}`]![0]!);
}

describe('the block hook sets the pair gate of a stereo machine', () => {
  it('sets it on the tracks of a stereo machine and leaves every other track as it was', async () => {
    const types = [STEREO, STOCK, MONO, STEREO, STOCK, STOCK, MONO, MONO, STEREO, STOCK, 0, 6, STOCK, MONO, STEREO, 7];
    const got = await after(rig([[STEREO, ROW_STEREO], [MONO, 0]], types));
    // stereo tracks: 1; stock: 1 (as the stock note start left it); mono machines: 0; other: untouched
    expect(got).toEqual(types.map((t) => (t === STEREO || t === STOCK ? 1 : 0)));
  });

  it('covers all 16 tracks', async () => {
    const got = await after(rig([[STEREO, ROW_STEREO]], all(STEREO)));
    expect(got).toEqual(all(1));
  });

  // the state word as the dispatch code left it before it set the bit: an image with this hook and an older machines service behaves as without the hook
  it('writes no gate for a row that holds only track bits', async () => {
    const got = await after(rig([[STEREO, 0xffff]], all(STEREO)));
    expect(got).toEqual(all(0));
  });

  // Parking a row (its module left) or a guard fault sets word 10 to the row's type and leaves the state word, so the bit is still there
  it('writes no gate for a parked stereo row', async () => {
    const r = rig([[STEREO, ROW_STEREO]], all(STEREO));
    r.poke(nw(TABLE) + 10, STEREO);
    expect(await after(r)).toEqual(all(0));
  });

  it('leaves the gate of a mono machine alone, whatever it holds', async () => {
    const r = rig([[MONO, 0]], all(MONO));
    r.poke(nw(gateAddress(5)), 1);
    const got = await after(r);
    expect(got).toEqual(Array.from({ length: 16 }, (_, t) => (t === 5 ? 1 : 0)));
  });

  it('does nothing for a stock machine, with no row at all', async () => {
    const got = await after(rig([], all(STOCK)));
    expect(got).toEqual(all(1));
  });

  it('follows the row: a freed row is no machine, a row of another type is not matched', async () => {
    const r = rig([[STEREO, ROW_STEREO]], all(STEREO));
    r.dm.set(nw(TABLE), 0xffffffff); // freed
    r.dm.set(nw(TABLE) + VOICE_ROW, 0);
    expect(await after(r)).toEqual(all(0));
    const q = rig([[STEREO + 1, ROW_STEREO]], all(STEREO));
    expect(await after(q)).toEqual(all(0));
  });
});
