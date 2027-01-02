// The lines of the picture. One line stands for all the edges between a frame and what it shares them with;
// every other edge has its own line.
import type { TopologyEdge, TopologyNode } from '@digi/devices/topology';
import type { Frame } from './frames.ts';

export interface Line {
  /** The id of a box or of a frame. */
  from: string;
  to: string;
  edges: TopologyEdge[];
  /** A step of the main way of the sound: not a send, a return, an input or a way past a step. */
  main: boolean;
}

export const lineKey = (line: { from: string; to: string }) => `${line.from} ${line.to}`;

/** `path`: the ids of the steps of the path, without the inputs. */
export function linesOf(
  nodes: readonly TopologyNode[],
  path: readonly string[],
  frames: readonly Frame[],
  edges: readonly TopologyEdge[],
): Line[] {
  const framed = new Set(frames.flatMap((frame) => frame.members));
  const loose = nodes.map((node) => node.id).filter((id) => !framed.has(id));
  const units = [
    ...frames.map((frame) => ({
      id: frame.id,
      out: frame.chain ? frame.members.slice(-1) : frame.members,
      in: frame.chain ? frame.members.slice(0, 1) : frame.members,
    })),
    ...loose.map((id) => ({ id, out: [id], in: [id] })),
  ];
  const between = (from: string, to: string) => edges.find((edge) => edge.from === from && edge.to === to);
  const steps = loose.filter((id) => path.includes(id));
  const main = (from: string, to: string) =>
    steps.includes(from) && steps.includes(to) && !steps.some((step) => between(from, step) && between(step, to));

  const shown = new Set<TopologyEdge>();
  const lines: Line[] = [];
  const add = (from: string, to: string, behind: TopologyEdge[]) => {
    behind.forEach((edge) => shown.add(edge));
    lines.push({ from, to, edges: behind, main: main(from, to) });
  };
  for (const from of units)
    for (const to of units) {
      if (from === to) continue;
      const behind = from.out.flatMap((a) => to.in.map((b) => between(a, b)));
      if (behind.every((edge) => edge && !shown.has(edge))) add(from.id, to.id, behind as TopologyEdge[]);
    }
  for (const edge of edges) if (!shown.has(edge)) add(edge.from, edge.to, [edge]);
  return lines;
}
