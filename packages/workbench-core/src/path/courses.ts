// What elk laid out: every node and the course of every edge. `layout.ts` asks elk to count all places from the
// left top corner of the picture.
import type { ElkExtendedEdge, ElkNode } from 'elkjs/lib/elk-api.js';

export type Point = [number, number];

export function coursesOf(root: ElkNode) {
  const nodes: ElkNode[] = [root];
  for (const node of nodes) nodes.push(...(node.children ?? []));
  const lines = new Map(
    nodes
      .flatMap((node) => (node.edges ?? []) as ElkExtendedEdge[])
      .map(({ id, sections }) => [
        id,
        (sections ?? [])
          .flatMap((section) => [section.startPoint, ...(section.bendPoints ?? []), section.endPoint])
          .map((point): Point => [point.x, point.y]),
      ]),
  );
  /** Without the root, which is the picture itself. */
  return { nodes: nodes.slice(1), lines };
}
