// The words of the page of one step of the signal path: what it is, what it is connected with, where the fact
// comes from, and its load.
import type { Topology, TopologyEdge, TopologyNode } from '@digi/devices/topology';
import { percent, type BoxCosts } from './box-costs.ts';
import { GROUPS, type Frame } from './frames.ts';
import { namesOf } from './names.ts';
import { alsoFrom } from './sources.ts';

export interface StepPageInput {
  topology: Topology;
  /** The node ids, edges and frames of the picture that has the step. */
  shown: ReadonlySet<string>;
  edges: readonly TopologyEdge[];
  frames: readonly Frame[];
  costs?: BoxCosts;
  /** The selected target counts the load of the sound chip; none without a target. */
  targetCounts?: boolean;
}

export interface StepPage {
  name: string;
  facts: string[];
  /** The anchor name of the DSP function that does the step. */
  fn?: string;
  /** The sums that the step has a part in; where there are none, `noLoad` says why. */
  load: string[];
  noLoad: string;
}

const list = (words: string[]) => [...new Set(words)].join(', ');

export function stepPage(input: StepPageInput, id: string): StepPage | undefined {
  const node = input.topology.nodes.find((candidate) => candidate.id === id);
  if (!node) return;
  const nameOf = namesOf(input.topology.nodes);
  const group = (member: string) => input.frames.find((frame) => frame.members.includes(member))?.group;
  /** A step in a named frame goes by the name of the frame. */
  const backName = (to: string) => {
    const of = group(to);
    return of ? GROUPS[of] : nameOf(to);
  };
  const from = list(input.edges.filter((edge) => edge.to === id).map((edge) => nameOf(edge.from)));
  const out = input.edges.filter((edge) => edge.from === id);
  const to = list(out.filter((edge) => !edge.feedback).map((edge) => nameOf(edge.to)));
  const back = list(out.filter((edge) => edge.feedback).map((edge) => backName(edge.to)));

  const also = list(alsoFrom(input.topology, id, input.shown));
  const own = input.costs?.boxes.get(id);
  const shared = (input.costs?.shared ?? []).filter((sum) => sum.nodes.includes(id));
  return {
    name: node.name,
    facts: [
      whatIs(node),
      from && `From: ${from}`,
      also && `Also from: ${also}`,
      to && `To: ${to}`,
      back && `Back to ${back}`,
      whatMoves(node, nameOf),
      proofOf(node, input.topology.readOn),
    ].filter((fact): fact is string => !!fact),
    fn: node.fn,
    load: [
      ...(own === undefined ? [] : [`${percent(own)} for this step, all tracks`]),
      ...shared.map(
        (sum) =>
          `${percent(sum.value)} together with ${list(sum.nodes.filter((other) => other !== id).map(nameOf))}, all tracks`,
      ),
    ],
    noLoad: noLoad(input),
  };
}

function whatIs(node: TopologyNode) {
  if (node.analog) return 'Analog circuit. No digikit modules here.';
  return node.owner === 'modulePlace' ? 'A place for a module.' : 'A step of the Elektron firmware.';
}

/** What moves the step in the path. */
function whatMoves({ setBy, orAfter }: TopologyNode, nameOf: (id: string) => string) {
  if (!orAfter) return setBy && `Moves with ${setBy}.`;
  const after = nameOf(orAfter);
  return setBy ? `${setBy} can also put it after the ${after}.` : `It can also run after the ${after}.`;
}

function proofOf({ proof }: TopologyNode, readOn: string) {
  if (proof === 'firmware') return `Read in the OS ${readOn} firmware.`;
  return proof === 'manual' ? 'From the manual.' : 'Not checked.';
}

function noLoad({ costs, targetCounts }: StepPageInput) {
  if (costs) return 'Not measured on its own.';
  return targetCounts === false ? 'Not measured on a device yet.' : 'Not measured.';
}
