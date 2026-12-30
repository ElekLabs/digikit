/**
 * The starts of an effect over a memory that is not all clear. The device clears the declared state at each start. It does
 * not clear the reserved memory (`.PKBSS`) at all, and data (`.VAR`, `.PKDATA`) has its loaded values only until the effect
 * first runs. So the case plays on a new load, again after off and on, and on a load over the words of an earlier module,
 * and the three outputs must be equal.
 */
import { START_SEED } from './cases.ts';
import type { FxRig } from './fx.ts';

/** One play of an effect case from its first block. */
export interface FxPlay {
  masters: number[][];
  worst: number;
  blocks: number;
  /** the first rule that a block broke, with where */
  failure: string | null;
}

export interface Starts {
  /** play the case on this rig; every rule of a case holds */
  play: (rig: FxRig) => Promise<FxPlay>;
  /** switch the effect off and on; the rule that the block which fades it out broke, or null */
  offAndOn: (rig: FxRig) => Promise<string | null>;
  open: () => Promise<FxRig>;
}

const sameOutput = (where: string, first: FxPlay, later: FxPlay, start: string): string | null => {
  if (later.failure) return `${start}: ${later.failure}`;
  for (const [k, master] of first.masters.entries()) {
    const i = master.findIndex((x, at) => !Object.is(x, later.masters[k]![at]));
    if (i >= 0)
      return (
        `${where}: the output depends on what the memory held: block ${k} sample ${i} is ${master[i]} on the first start ` +
        `and ${later.masters[k]![i]} ${start}; the device clears only the declared state at a start (keep what must start ` +
        'at zero there, and do not play what an earlier start or module left in .PKBSS or data)'
      );
  }
  return null;
};

/** The later starts of a case that played without a failure on `rig`: what differs from `first`, and the worst block. */
export async function laterStarts(
  where: string,
  rig: FxRig,
  first: FxPlay,
  { play, offAndOn, open }: Starts,
): Promise<{ failure: string | null; worst: number }> {
  const off = await offAndOn(rig);
  if (off) return { failure: `after off and on: ${off}`, worst: first.worst };
  const again = await play(rig);
  let failure = sameOutput(where, first, again, 'after off and on');
  let worst = Math.max(first.worst, again.worst);
  if (failure) return { failure, worst };
  const other = await open();
  try {
    other.fillReserved(START_SEED);
    const over = await play(other);
    failure = sameOutput(where, first, over, 'over the words of an earlier module');
    worst = Math.max(worst, over.worst);
  } finally {
    await other.close();
  }
  return { failure, worst };
}
