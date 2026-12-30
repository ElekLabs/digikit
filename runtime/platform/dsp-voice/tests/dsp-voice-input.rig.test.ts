/**
 * What core/dsp-voice hands a machine of the SDK contract, on the SHARC-only rig, through the probe `probe.s` beside the dyn-guard-nan fixture
 * (samples 0 to 7: the parameter words, the rest: the gate).
 *
 * The gate of `dk_voice_in` (sdk/decl [machine]) is 1 from a voice's note-on until the firmware's release byte of that voice
 * (dsp.voice.value.release_latch, a pulse of about one block on the Digitakt II) has been seen, then 0. The Digitone II has no release source yet:
 * its gate stays 1. On the Digitakt II, parameter words 4 and 5 come from knobs 6 and 7 when the row declares their ranges.
 */
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { frameHw, MachineRig, machineSpec, nw, RELEASE, type MachineBlock, type Param } from '@digi/sharc-rig-kit';

const PROBE = path.resolve(import.meta.dirname, '../../../../tests/fixtures/modules/dyn-guard-nan/src/dsp/probe.s');

async function open(device: 'dt2' | 'dn2', params?: Param[]): Promise<MachineRig> {
  const base = machineSpec('test/dyn-guard-nan', device)!;
  return MachineRig.open({
    ...base,
    sources: [PROBE],
    entry: '_pr_render',
    noteOn: '_pr_note_on',
    desc: '_pr_desc',
    params: params ?? base.params,
  });
}

const ran = (b: MachineBlock): MachineBlock => {
  expect(b.returned).toBe(true);
  return b;
};
const gate = async (r: MachineRig): Promise<number> => ran(await r.block('friendly')).samples[8]!;
const wordsOf = async (r: MachineRig): Promise<number[]> => ran(await r.block('friendly')).samples.slice(0, 8).map((x) => Math.round(x * 4096));
const knobs = (...positions: number[]): Param[] =>
  positions.map((k) => ({ id: `p${k}`, knob: k, lo: 0, hi: 0x7f00, default: 0x100 * (k + 1), stock: false, latchedWord: null }));

describe('the words and the gate a machine of the contract is handed', () => {
  it('a machine with parameters on knobs 6 and 7 gets six words', async () => {
    const r = await open('dt2', knobs(1, 2, 4, 5, 6, 7));
    try {
      r.trigger();
      expect(await wordsOf(r)).toEqual([0x200, 0x300, 0x500, 0x600, 0x700, 0x800, 0, 0]);
    } finally {
      await r.close();
    }
  });

  it('a machine of four parameters gets four words', async () => {
    const r = await open('dt2', knobs(1, 2, 4, 5));
    try {
      // knobs 6 and 7 hold words the machine did not declare
      r.hw(frameHw(r.spec.frame, 0, 6), 0x1234);
      r.hw(frameHw(r.spec.frame, 0, 7), 0x6400);
      r.trigger();
      expect(await wordsOf(r)).toEqual([0x200, 0x300, 0x500, 0x600, 0, 0, 0, 0]);
    } finally {
      await r.close();
    }
  });

  it('the gate is held from the note-on until the release pulse', async () => {
    const r = await open('dt2');
    try {
      r.select(3); // voice 6: byte 2 of the release word at +4
      r.trigger();
      expect([await gate(r), await gate(r), await gate(r)]).toEqual([1, 1, 1]);
      r.release();
      expect([await gate(r), await gate(r), await gate(r)], 'the pulse lasts one block, the gate stays down').toEqual([0, 0, 0]);
      r.trigger();
      expect(await gate(r), 'a new note').toBe(1);
    } finally {
      await r.close();
    }
  });

  it('the release of another voice leaves the gate', async () => {
    const r = await open('dt2');
    try {
      r.select(3);
      r.trigger();
      await gate(r);
      // voice 4 (the release word at +4, byte 0) and voice 2 (the word before, byte 2)
      r.poke(nw(RELEASE), 1 << 16);
      r.poke(nw(RELEASE) + 1, 1);
      r.use(3);
      expect(await gate(r)).toBe(1);
    } finally {
      await r.close();
    }
  });

  it('the Digitone gate stays 1', async () => {
    const r = await open('dn2');
    try {
      r.trigger();
      await r.block('friendly');
      r.release();
      expect([await gate(r), await gate(r)]).toEqual([1, 1]);
    } finally {
      await r.close();
    }
  });

  it.each(['dt2', 'dn2'] as const)("a track's state is zeroed at its first note-on and then only the clear bytes: %s", async (device) => {
    const r = await open(device);
    try {
      const b = r.built;
      const at = b.state + b.stride * r.track;
      const n = b.stride / 4;
      for (let k = 0; k < n; k++) r.poke(nw(at) + k, 0xdeadbeef); // garbage
      const state = async (): Promise<(number | null)[]> => {
        r.trigger();
        return ran(await r.block('friendly', [[at, n]])).extra[0]!;
      };
      await state(); // the Digitone II rig sees the trigger edge from the second call on
      expect(await state()).toEqual(Array.from({ length: n }, () => 0));
      r.poke(nw(at), 0x1234); // a note-on again: the clear bytes (0) only
      expect((await state())[0]).toBe(0x1234);
    } finally {
      await r.close();
    }
  });
});
