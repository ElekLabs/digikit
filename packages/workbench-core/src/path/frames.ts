// Which boxes of a column stand in one quiet frame: boxes that share an input and an output, and the analog
// effects, which are one block. Both come from the edges and the nodes, never from a device or a list of ids.
import type { TopologyEdge, TopologyNode } from '@digi/devices/topology';

export interface Frame {
  id: string;
  members: string[];
  /** A chain is entered at its first box and left at its last; else each box is entered and left. */
  chain: boolean;
  title?: string;
}

/** The sources of the edges into each of the boxes that come from none of them; with `back`, the targets out. */
function shared(ids: string[], edges: readonly TopologyEdge[], back: boolean): string[] {
  const [near, far] = back ? (['from', 'to'] as const) : (['to', 'from'] as const);
  const [first, ...rest] = ids.map((id) => edges.filter((e) => e[near] === id).map((e) => e[far]));
  return first!.filter((other) => !ids.includes(other) && rest.every((others) => others.includes(other)));
}

const joined = (ids: string[], edges: readonly TopologyEdge[]) =>
  shared(ids, edges, false).length > 0 && shared(ids, edges, true).length > 0;

/** `block` is the name of the chain that a node belongs to, if any. */
export function framesOf(
  column: readonly TopologyNode[],
  edges: readonly TopologyEdge[],
  block: (node: TopologyNode) => string | undefined,
): Frame[] {
  const out: Frame[] = [];
  for (let start = 0; start < column.length;) {
    const title = block(column[start]!);
    let end = start + 1;
    if (title) while (end < column.length && block(column[end]!) === title) end += 1;
    else
      while (
        end < column.length &&
        !block(column[end]!) &&
        joined(
          column.slice(start, end + 1).map((node) => node.id),
          edges,
        )
      )
        end += 1;
    const members = column.slice(start, end).map((node) => node.id);
    if (members.length > 1) out.push({ id: `frame-${members[0]}`, members, chain: !!title, title });
    start = end;
  }
  return out;
}
