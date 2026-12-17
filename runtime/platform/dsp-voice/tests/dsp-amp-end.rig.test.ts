/**
 * The machines service's dispatch code ends a voice once the stock amp envelope of its voice has been released and has faded out (docs/findings/215), on the SHARC-only rig, both devices.
 *
 * A looping machine never returns DK_DONE. The engine's amp record of the voice (11 words, `AMP_REC` stands in for `dsp.voice.value.amp_record_base`; DT2 the even voice of the track, DN2 the slot)
 * holds the phase in word 7 and the gain, a float32, in word 10. The rule: the voice ends after a block that is not its note-on block, when the phase is the release (4) and the gain's magnitude is
 * under -96 dB (1.585e-5); never in the note-on block (the record may still be the old note's: the engine's stage runs after the hook) and never in another phase, whatever the gain. test/sine
 * returns DK_OK for 2 s, so these blocks run it as a loop.
 */
import { describe, expect, it } from 'vitest';
import { AMP_REC, MachineRig, machineSpec, nw, REC, RECORDS } from '@digi/sharc-rig-kit';

const PHASE_WORD = 7;
const GAIN_WORD = 10;
const RECORD_WORDS = 11;
const ATTACK = 2;
const HOLD = 3;
const RELEASE = 4;
const DECAY = 1;

const f32bits = (x: number): number => new Uint32Array(new Float32Array([x]).buffer)[0]!;

/** Writes the stock amp record of `voice`. */
function amp(rig: MachineRig, voice: number, phase: number, gain: number): void {
  rig.poke(nw(AMP_REC) + voice * RECORD_WORDS + PHASE_WORD, phase);
  rig.poke(nw(AMP_REC) + voice * RECORD_WORDS + GAIN_WORD, f32bits(gain));
}

/** One block, and whether the adapter still counts the voice as running after it (DT2: ACTIVE of the voice record; DN2: the phase of the slot's record, 0 silent). */
async function block(rig: MachineRig): Promise<boolean> {
  const watch: [number, number] =
    rig.device === 'dn2' ? [rig.built.data._dv_cst! + 16 * rig.voice, 1] : [RECORDS + rig.voice * REC + 0x1b8, 1];
  const out = await rig.block('friendly', [watch]);
  const word = out.extra[0]![0] ?? 0;
  return (rig.device === 'dn2' ? word : word & 0xff) !== 0;
}

/** A note that has played its note-on block, the amp as the engine leaves it a block after the start: held. */
async function playing(device: 'dt2' | 'dn2'): Promise<MachineRig> {
  const rig = await MachineRig.open(machineSpec('test/sine', device)!);
  rig.setParam('level', 0x7f00);
  rig.setNote(60, 100);
  amp(rig, rig.voice, RELEASE, 0); // the old note's record, released and silent: the start block must not read it
  rig.trigger();
  if (device === 'dn2') expect(await block(rig), 'the edge block arms the slot').toBe(true);
  expect(await block(rig), 'the note-on block does not look at the amp').toBe(true);
  amp(rig, rig.voice, HOLD, -1);
  return rig;
}

describe.each(['dt2', 'dn2'] as const)('a released and faded amp ends the voice on the %s', (device) => {
  it('keeps the voice while the envelope is not released, whatever its gain', async () => {
    const rig = await playing(device);
    try {
      for (const phase of [0, DECAY, ATTACK, HOLD, 5, 6]) {
        for (const gain of [0, -1e-9, -1e-6, -0.5]) {
          amp(rig, rig.voice, phase, gain);
          expect(await block(rig), `phase ${phase}, gain ${gain}`).toBe(true);
        }
      }
    } finally {
      await rig.close();
    }
  });

  it('keeps the voice through the tail and ends it under the level, in the block after the amp got there', async () => {
    const rig = await playing(device);
    try {
      for (const gain of [-1, -0.25, -1e-3, -2e-5]) {
        amp(rig, rig.voice, RELEASE, gain);
        expect(await block(rig), `release at ${gain}`).toBe(true);
      }
      amp(rig, rig.voice, RELEASE, -1e-5);
      expect(await block(rig), 'the tail is under -96 dB').toBe(false);
      expect(await block(rig), 'the voice stays ended').toBe(false);
    } finally {
      await rig.close();
    }
  });

  it('judges the magnitude: a gain of 0 or a positive one ends it as well', async () => {
    for (const gain of [0, 1e-6, -3e-38]) {
      const rig = await playing(device);
      try {
        amp(rig, rig.voice, RELEASE, gain);
        expect(await block(rig), `release at ${gain}`).toBe(false);
      } finally {
        await rig.close();
      }
    }
  });

  it('does not end a new note on the record of the old one: the note-on block is not judged, and the engine moves the record on', async () => {
    const rig = await playing(device);
    try {
      amp(rig, rig.voice, RELEASE, -1e-9); // the old note has faded under the level and the voice is still ours
      rig.trigger();
      if (device === 'dn2') expect(await block(rig), 'the edge block').toBe(true);
      expect(await block(rig), 'the note-on block of the new note').toBe(true);
      amp(rig, rig.voice, HOLD, -1); // the stage has run after the hook in that block: the new note holds
      expect(await block(rig), 'the block after').toBe(true);
    } finally {
      await rig.close();
    }
  });

  it('reads the record of its own voice only', async () => {
    const rig = await playing(device);
    try {
      for (let other = 0; other < 16; other++) if (other !== rig.voice) amp(rig, other, RELEASE, 0);
      expect(await block(rig)).toBe(true);
    } finally {
      await rig.close();
    }
  });
});
