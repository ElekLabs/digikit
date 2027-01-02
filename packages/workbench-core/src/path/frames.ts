// Which steps of a path stand in one frame: steps that share an input and an output, and the analog effects that
// all tracks share, which are one block. Both come from the edges and the nodes.
import type { TopologyEdge, TopologyNode } from '@digi/devices/topology';

/** The names of the frames. */
export const GROUPS = { sends: 'Sends', analogFx: 'Analog FX block' } as const;
export type Group = keyof typeof GROUPS;

export interface Frame {
  id: string;
  members: string[];
  /** A chain is entered at its first box and left at its last; else each box is entered and left. */
  chain: boolean;
  group?: Group;
}

/** The sources of the edges into each of the boxes that come from none of them; with `back`, the targets out. */
function shared(ids: string[], edges: readonly TopologyEdge[], back: boolean): string[] {
  const [near, far] = back ? (['from', 'to'] as const) : (['to', 'from'] as const);
  const [first, ...rest] = ids.map((id) => edges.filter((e) => e[near] === id).map((e) => e[far]));
  return first!.filter((other) => !ids.includes(other) && rest.every((others) => others.includes(other)));
}

const joined = (ids: string[], edges: readonly TopologyEdge[]) =>
  shared(ids, edges, false).length > 0 && shared(ids, edges, true).length > 0;

const ofBlock = (node: TopologyNode) => node.analog && !node.tracks.length;

/** What a frame is: the analog block, or what the ids of all its members say they are. */
function groupOf(members: string[], chain: boolean): Group | undefined {
  if (chain) return 'analogFx';
  return members.every((id) => id.startsWith('send.')) ? 'sends' : undefined;
}

export function framesOf(path: readonly TopologyNode[], edges: readonly TopologyEdge[]): Frame[] {
  const fed = (from: TopologyNode, to: TopologyNode) => edges.some((e) => e.from === from.id && e.to === to.id);
  const ids = (start: number, end: number) => path.slice(start, end).map((node) => node.id);
  const out: Frame[] = [];
  for (let start = 0; start < path.length;) {
    let end = start + 1;
    const chain = ofBlock(path[start]!);
    if (chain) while (end < path.length && ofBlock(path[end]!) && fed(path[end - 1]!, path[end]!)) end += 1;
    else while (end < path.length && !ofBlock(path[end]!) && joined(ids(start, end + 1), edges)) end += 1;
    const members = ids(start, end);
    if (members.length > 1) out.push({ id: `frame-${members[0]}`, members, chain, group: groupOf(members, chain) });
    start = end;
  }
  return out;
}
