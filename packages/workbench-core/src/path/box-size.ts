// The size of a box of the picture, from the words of its node. A small step of a track is lower than its source
// and the steps with their own knobs: one line for its name and number where both fit.
import type { TopologyNode } from '@digi/devices/topology';
import { wordsOf } from './box-words.ts';

/** Room for the icon and the longest name of the data on one line. */
const WIDTH = 184;
/** What one line of a name holds, and what it holds beside a number. */
const LETTERS = 22;
const BESIDE_NUMBER = 13;
export const ONE_LINE = 30;
const TWO_LINES = 42;
const TALL = 46;
const LINE = 18;

/** A small stage: a step of a track that is not its source and has no knobs of its own. `source`: nothing on the
 * path feeds the node. */
export const smallStage = (node: TopologyNode, source: boolean) =>
  !source && node.tracks.length > 0 && !node.part?.startsWith(node.id);

export function boxSize(node: TopologyNode, source: boolean) {
  const low = smallStage(node, source);
  const oneLine = !wordsOf(node, (id) => id) && node.name.length <= BESIDE_NUMBER;
  const name = LINE * (Math.ceil(node.name.length / LETTERS) - 1);
  return { width: WIDTH, height: low ? (oneLine ? ONE_LINE : TWO_LINES + name) : TALL + name };
}
