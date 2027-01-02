// The cases of long-loop-cases.ts on the SHARC voice of both devices.
import { MachineRig, machineSpec, nw, openRig, publish } from '@digi/sharc-rig-kit';
import { describe, expect, it } from 'vitest';
import { loopOf } from './loop-ideal.ts';
import { BOUND, faultOf, idealSteps, longLoopCases, pcm16, playOf, type LongCase, type Played } from './long-loop-cases.ts';

// The left plane in external memory, as a normal-word address: two frames a word.
const PLANE = 0x10010000;
/** The words of the voice's state that hold its cursor: the frame and the fraction (SHOT_ST_INDEX and _FRAC of shot.s). */
const CURSOR = 2;
/** More than a reader takes around a place. */
const AROUND = 64;

/** Write the frames that the case reads, and no others: a sample of millions of frames costs what its steps look at. */
function writeSample(rig: MachineRig, c: LongCase, ideal: readonly Played[], written: Set<number>): void {
  const lengths = c.steps.flatMap((s) => {
    const { first, end } = loopOf(c.frames, s.words, c.reverse);
    return [end - first, 0];
  });
  const places = [0, c.frames - 1, ...ideal.flatMap((p) => p.places.filter((_, n) => n % AROUND === 0 || n === p.places.length - 1))];
  for (const place of places)
    for (const length of new Set(lengths))
      for (const at of [place, place + (c.reverse ? length : -length)]) {
        const from = Math.max(0, (Math.floor(at) - 2 * AROUND) >> 1);
        const to = Math.min((c.frames - 1) >> 1, (Math.floor(at) + 2 * AROUND) >> 1);
        for (let word = from; word <= to; word++) {
          if (written.has(word)) continue;
          written.add(word);
          const high = 2 * word + 1 < c.frames ? pcm16(2 * word + 1) : 0;
          rig.poke(PLANE + word, ((pcm16(2 * word) & 0xffff) | (high << 16)) >>> 0);
        }
      }
}

/**
 * The SHARC voice's bound. It adds two things that are not the length of a sample: the weight of a value may be that of the frame beside its place (3 / fade),
 * and the step of a fade is floor(2^31 / fade) (`_dk_loop_fade_take`),
 * short by at most 1 part in that number (0.5 % at 10,821,640 frames; the case of the longest fade measures 0.28 % of full scale).
 */
const boundOf = (fade: number): number => BOUND + (fade ? 3 / fade + (2 * fade) / 2 ** 31 : 0);

async function play(rig: MachineRig, c: LongCase): Promise<number[][]> {
  const state = nw(rig.built.state);
  const got: number[][] = [];
  const block = async () => {
    const b = await rig.block();
    if (!b.returned) throw new Error(`${c.name}: ${b.halt}`);
    return b.samples;
  };
  for (const [k, step] of c.steps.entries()) {
    rig.setParams(Object.entries({ smp: 0, start: 0, play: playOf(c), pitch: 16384, ...step.words }));
    // two blocks set the voice up (the Digitone II starts a note in the block after the trigger); then the cursor goes where the case looks
    if (k === 0) {
      rig.trigger();
      await block();
      await block();
    }
    if (step.seek !== undefined) {
      rig.poke(state + CURSOR, step.seek);
      rig.poke(state + CURSOR + 1, 0);
    }
    const values: number[] = [];
    for (let n = 0; n < step.blocks; n++) values.push(...(await block()));
    got.push(values);
  }
  return got;
}

describe.each(['dn2', 'dt2'] as const)('long loops and long fades of SHOT (%s)', (device) => {
  it('play as the ideal signal', async () => {
    const spec = machineSpec('digikit/shot', device)!;
    const failures: string[] = [];
    let rig: MachineRig | undefined;
    let frames = 0;
    let hz = 0;
    let written = new Set<number>();
    try {
      for (const c of longLoopCases()) {
        // a rig for each sample: its memory holds the frames of the cases before
        if (!rig || frames !== c.frames || hz !== c.hz) {
          await rig?.close();
          rig = await MachineRig.open(spec, { open: openRig });
          ({ frames, hz } = c);
          written = new Set();
          publish((a, w) => rig!.poke(a, w), nw(rig.built.data[spec.sampleRecords!]!), 0, frames, hz, 1, 7, PLANE, PLANE);
        }
        const ideal = idealSteps(c, false);
        writeSample(rig, c, ideal, written);
        const fault = faultOf(c, ideal, await play(rig, c), boundOf);
        if (fault) failures.push(fault);
      }
    } finally {
      await rig?.close();
    }
    expect(failures).toEqual([]);
  }, 900_000);
});
