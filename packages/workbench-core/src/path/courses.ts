// What elk laid out, counted from the left top corner of the picture: every node and the course of every edge.
// elk itself counts a child from its parent, and an edge from the node that it names as its container.
import type { ElkExtendedEdge, ElkNode } from 'elkjs/lib/elk-api.js';

export type Point = [number, number];

export function coursesOf(root: ElkNode) {
  const nodes: { node: ElkNode; x: number; y: number }[] = [];
  const walk = (node: ElkNode, x: number, y: number) => {
    nodes.push({ node, x, y });
    for (const child of node.children ?? []) walk(child, x + child.x!, y + child.y!);
  };
  walk(root, 0, 0);
  const origins = new Map(nodes.map(({ node, x, y }) => [node.id, [x, y] as const]));
  const lines = new Map<string, Point[]>();
  for (const { node } of nodes)
    for (const edge of node.edges ?? []) {
      const { id, sections, container } = edge as ElkExtendedEdge & { container?: string };
      const [x, y] = origins.get(container ?? node.id)!;
      const points = (sections ?? []).flatMap((section) => [
        section.startPoint,
        ...(section.bendPoints ?? []),
        section.endPoint,
      ]);
      lines.set(
        id,
        points.map((point) => [x + point.x, y + point.y]),
      );
    }
  /** Without the root, which is the picture itself. */
  return { nodes: nodes.slice(1), lines };
}
