/**
 * The common cases that every filter passes, and its cost claim. Each call of each case is checked (`filterCallFailure`);
 * a case then checks what it is about. The claim is in instructions for one block: `coef` once for each voice, `process` once
 * for each channel. `filterSuite` (suite.ts) makes a test of each case.
 */
import { filterCallFailure, signalBlock } from './checks.ts';
import { FilterRig, type FilterCall, type FilterRigOptions, type FilterSpec } from './filter.ts';
import { PyRandom } from './prng.ts';

export interface FilterClaim {
  coef: number;
  process: number;
}

export interface FilterWorst {
  coef: number;
  process: number;
}

type Knobs = [cutoff: number, k1: number, k2: number];
const MID: Knobs = [0.5, 0.25, 0.6];

/** A rig that fails a case on the first call that breaks a rule, and keeps the largest counts. */
class Checked {
  private k = 0;
  readonly rig: FilterRig;
  readonly worst: FilterWorst;
  private readonly name: string;
  private readonly claim: FilterClaim;

  constructor(rig: FilterRig, name: string, claim: FilterClaim, worst: FilterWorst) {
    this.rig = rig;
    this.name = name;
    this.claim = claim;
    this.worst = worst;
  }

  private check(entry: 'coef' | 'process', knobs: Knobs, c: FilterCall): FilterCall {
    const where = `case ${this.name}, call ${this.k++} (${entry}, cutoff ${knobs[0]}, knobs ${knobs[1]} and ${knobs[2]})`;
    const failure =
      filterCallFailure(where, c, this.rig.stepLimit) ??
      (c.instructions > this.claim[entry]
        ? `${where}: ${c.instructions} instructions, the claim is ${this.claim[entry]}`
        : null);
    if (failure) throw new Error(failure);
    this.worst[entry] = Math.max(this.worst[entry], c.instructions);
    return c;
  }

  async coef(voice: number, knobs: Knobs): Promise<void> {
    this.check('coef', knobs, await this.rig.coef(voice, ...knobs));
  }

  /** One block of one voice: `coef`, then `process` for each given channel. */
  async block(voice: number, knobs: Knobs, channels: readonly ArrayLike<number>[]): Promise<number[][]> {
    await this.coef(voice, knobs);
    const out: number[][] = [];
    for (const [ch, x] of channels.entries())
      out.push(this.check('process', knobs, await this.rig.process(voice, ch, x)).samples);
    return out;
  }
}

/** Channel `ch` of block `k` of a test signal. */
const input = (signal: string, k: number, ch = 0): number[] =>
  signalBlock(signal, k, new PyRandom(1000 + k)).slice(32 * ch, 32 * ch + 32);

async function run(c: Checked, signal: string, blocks: number, knobs: (k: number) => Knobs, voice = 0, ch = 0) {
  const out: number[] = [];
  for (let k = 0; k < blocks; k++) out.push(...(await c.block(voice, knobs(k), [input(signal, k, ch)]))[0]!);
  return out;
}

const same = (what: string, a: readonly number[], b: readonly number[]): void => {
  const i = a.findIndex((x, n) => !Object.is(x, b[n]));
  if (i >= 0 || a.length !== b.length) throw new Error(`${what}: sample ${i} is ${a[i]}, not ${b[i]}`);
};

const audible = (what: string, a: readonly number[]): void => {
  if (!a.some((x) => Math.abs(x) > 1e-4)) throw new Error(`${what}: the output is silent`);
};

export const FILTER_CASES: Record<string, (c: Checked) => Promise<void>> = {
  async 'silence in gives silence out'(c) {
    const out = await run(c, 'silence', 4, () => MID);
    same('silence', out, Array<number>(out.length).fill(0));
  },
  async 'an impulse rings'(c) {
    const out = await run(c, 'impulse', 8, () => MID);
    audible('impulse', out);
    const dry = Array.from({ length: 8 }, (_, k) => input('impulse', k)).flat();
    if (out.every((x, n) => x === dry[n])) throw new Error('impulse: the block did not change');
  },
  async 'a sweep passes'(c) {
    audible('sweep', await run(c, 'sweep', 64, () => MID));
  },
  async 'noise at full level stays bounded'(c) {
    audible('noise', await run(c, 'noise', 32, () => [0.5, 0, 1]));
  },
  async 'every knob at each of its ends'(c) {
    for (let corner = 0; corner < 8; corner++) {
      const knobs: Knobs = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
      await run(c, 'square', 6, () => knobs);
    }
  },
  async 'the cutoff moves in every block'(c) {
    const rng = new PyRandom(77);
    await run(c, 'noise', 64, () => [rng.uniform(0, 1), 0.3, 1]);
  },
  async 'two voices stay apart'(c) {
    const other: Knobs = [0.8, 0.9, 0.2];
    const alone = await run(c, 'noise', 8, () => MID);
    c.rig.clear(0);
    const out: number[] = [];
    for (let k = 0; k < 8; k++) {
      out.push(...(await c.block(0, MID, [input('noise', k)]))[0]!);
      await c.block(1, other, [input('square', k)]);
    }
    same('voice 0 beside voice 1', out, alone);
  },
  async 'the two channels of a stereo voice stay apart'(c) {
    const left = await run(c, 'noise', 8, () => MID, 1, 0);
    const right = await run(c, 'noise', 8, () => MID, 0, 1);
    c.rig.clear(0);
    const both: [number[], number[]] = [[], []];
    for (let k = 0; k < 8; k++) {
      const [l, r] = await c.block(0, MID, [input('noise', k, 0), input('noise', k, 1)]);
      both[0].push(...l!);
      both[1].push(...r!);
    }
    same('left of a pair', both[0], left);
    same('right of a pair', both[1], right);
  },
  async 'a new note takes the knobs at once'(c) {
    const next: Knobs = [0.9, 0.1, 1];
    await c.coef(1, next);
    await run(c, 'noise', 4, () => MID);
    c.rig.noteOn(0);
    await c.coef(0, next);
    same('coefficients after a new note', (await c.rig.peek(0)).coef, (await c.rig.peek(1)).coef);
  },
  async 'a knob that is not a number or is infinite leaves no trace'(c) {
    for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
      await run(c, 'noise', 2, () => [bad, bad, bad]);
      await run(c, 'noise', 2, () => MID);
    }
    // long enough for a smoother with the 22 ms of the stock knobs to arrive
    for (let k = 0; k < 400; k++) await c.coef(0, MID);
    await c.coef(1, MID);
    same('coefficients after bad knobs', (await c.rig.peek(0)).coef, (await c.rig.peek(1)).coef);
  },
  async 'a cleared voice forgets what it played'(c) {
    const fresh = await run(c, 'impulse', 6, () => MID);
    await run(c, 'noise', 8, () => [0.2, 0.8, 1]);
    c.rig.clear(0);
    same('after clear', await run(c, 'impulse', 6, () => MID), fresh);
  },
};

/** Run one case on a rig of its own; returns the largest counts it saw. */
export async function runFilterCase(
  spec: FilterSpec,
  name: string,
  claim: FilterClaim,
  o: FilterRigOptions = {},
): Promise<FilterWorst> {
  const rig = await FilterRig.open(spec, { voices: 2, channels: 2, ...o });
  try {
    const worst: FilterWorst = { coef: 0, process: 0 };
    await FILTER_CASES[name]!(new Checked(rig, name, claim, worst));
    return worst;
  } finally {
    await rig.close();
  }
}
