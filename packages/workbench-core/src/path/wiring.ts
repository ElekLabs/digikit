// What the resting picture draws for the edges of a path: arrows between neighbours, one line for all the edges
// that a frame stands for, and a short text for an edge that skips a box. Every edge is shown by one of the three.
import type { TopologyEdge } from '@digi/devices/topology';
import type { Frame } from './frames.ts';

export interface Line {
  from: string;
  to: string;
  proof: TopologyEdge['proof'];
  /** The main way of a track: not a send or a return. */
  main: boolean;
}

export interface Wiring {
  /** The edge to the next box of the column, by the id of the box it leaves. */
  next: Map<string, TopologyEdge>;
  lines: Line[];
  /** The edges that a box names in words, by the id of the box. */
  skips: Map<string, TopologyEdge[]>;
}

interface Place {
  column: number;
  at: number;
}

/** `columns`: the ids of each column, from the top. `edges`: those between the boxes of the path. */
export function wiring(columns: string[][], frames: readonly Frame[], edges: readonly TopologyEdge[]): Wiring {
  const places = new Map<string, Place>(
    columns.flatMap((ids, column) => ids.map((id, at): [string, Place] => [id, { column, at }])),
  );
  const frameOf = (id: string) => frames.find((frame) => frame.members.includes(id));
  const edge = (from: string, to: string) => edges.find((e) => e.from === from && e.to === to);
  const shown = new Set<TopologyEdge>();

  const next = new Map<string, TopologyEdge>();
  for (const ids of columns)
    ids.slice(1).forEach((to, at) => {
      const found = frameOf(ids[at]!) === frameOf(to) ? edge(ids[at]!, to) : undefined;
      if (!found) return;
      next.set(found.from, found);
      shown.add(found);
    });

  // a unit is a frame or a box on its own: a line joins two of them when every edge between their ends is there
  const units = [
    ...frames.map((frame) => ({
      id: frame.id,
      framed: true,
      out: frame.chain ? frame.members.slice(-1) : frame.members,
      in: frame.chain ? frame.members.slice(0, 1) : frame.members,
    })),
    ...columns.flat().flatMap((id) => (frameOf(id) ? [] : [{ id, framed: false, out: [id], in: [id] }])),
  ];
  const lines: Line[] = [];
  for (const from of units)
    for (const to of units) {
      if (from === to) continue;
      const behind = from.out.flatMap((a) => to.in.map((b) => edge(a, b)));
      if (behind.some((found) => !found || shown.has(found))) continue;
      const all = behind as TopologyEdge[];
      // two boxes of one column that are not neighbours are named in words
      if (!from.framed && !to.framed && places.get(from.id)!.column === places.get(to.id)!.column) continue;
      for (const found of all) shown.add(found);
      const proof = all.some((found) => found.proof === 'none') ? 'none' : all[0]!.proof;
      lines.push({ from: from.id, to: to.id, proof, main: !from.framed && !to.framed });
    }

  const skips = new Map<string, TopologyEdge[]>();
  for (const found of edges) {
    if (shown.has(found)) continue;
    const [from, to] = [places.get(found.from)!, places.get(found.to)!];
    if (from.column === to.column) skips.set(found.from, [...(skips.get(found.from) ?? []), found]);
    // an edge into or out of one box of a frame stays a line of its own
    else lines.push({ from: found.from, to: found.to, proof: found.proof, main: false });
  }
  return { next, lines, skips };
}
