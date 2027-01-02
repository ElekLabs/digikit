// What makes the main way one straight line: elk spreads the ends of a box's lines along its side, so a straight
// line can join two boxes that do not stand under each other. A second layout gets fixed ends: the main line in
// the middle of the box and the others beside it, in the order that the first layout gave them.
import type { ElkExtendedEdge, ElkNode, ElkPort } from 'elkjs/lib/elk-api.js';
import { coursesOf } from './courses.ts';

/** Between the ends of two lines on one side of a box; less where that many do not fit. */
const GAP = 40;
/** From the outermost end to the corner of its box. */
const EDGE = 8;
const SIDES = [
  ['sources', 'SOUTH'],
  ['targets', 'NORTH'],
] as const;

/** `graph`: what the first layout got; `first`: its result; `main`: the ids of the edges of the main way. */
export function withSpine(graph: ElkNode, first: ElkNode, main: ReadonlySet<string>): ElkNode {
  const ends = endsOf(first);
  const out = structuredClone(graph);
  const boxes = new Map<string, ElkNode>();
  const collect = (node: ElkNode) => {
    if (!node.children) boxes.set(node.id, node);
    node.children?.forEach(collect);
  };
  collect(out);

  /** The edge ends on each side of each box. */
  const sides = new Map<string, { edge: ElkExtendedEdge; key: 'sources' | 'targets'; side: string; box: ElkNode }[]>();
  for (const edge of out.edges!)
    for (const [key, side] of SIDES) {
      const box = boxes.get(edge[key][0]!);
      if (!box) continue;
      const at = `${box.id} ${side}`;
      sides.set(at, [...(sides.get(at) ?? []), { edge, key, side, box }]);
    }
  for (const list of sides.values()) {
    list.sort((a, b) => ends.get(`${a.edge.id} ${a.side}`)! - ends.get(`${b.edge.id} ${b.side}`)!);
    const found = list.findIndex(({ edge }) => main.has(edge.id));
    const middle = found < 0 ? (list.length - 1) / 2 : found;
    const farthest = Math.max(middle, list.length - 1 - middle);
    const gap = Math.min(GAP, (list[0]!.box.width! / 2 - EDGE) / farthest);
    list.forEach(({ edge, key, side, box }, at) => {
      const port: ElkPort = {
        id: `${edge.id} ${side}`,
        x: box.width! / 2 + (at - middle) * gap,
        y: side === 'SOUTH' ? box.height! : 0,
        layoutOptions: { 'elk.port.side': side },
      };
      (box.ports ??= []).push(port);
      box.layoutOptions = { ...box.layoutOptions, 'elk.portConstraints': 'FIXED_POS' };
      edge[key] = [port.id];
    });
  }
  return out;
}

/** Where each edge starts and ends, from the left of the picture, by edge id and side. */
function endsOf(root: ElkNode): Map<string, number> {
  return new Map(
    [...coursesOf(root).lines].flatMap(([id, points]): [string, number][] => [
      [`${id} SOUTH`, points[0]![0]],
      [`${id} NORTH`, points.at(-1)![0]],
    ]),
  );
}
