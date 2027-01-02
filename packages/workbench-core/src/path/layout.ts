// Where the boxes, the frames and the lines of a graph stand. elkjs places them, from top to bottom; the caller
// brings it, so that the app can run on places that were calculated before.
import type { ELK, ElkExtendedEdge, ElkNode } from 'elkjs/lib/elk-api';
import { boxSize } from './box-size.ts';
import type { Graph } from './graph.ts';
import { lineKey } from './lines.ts';
import { mainAtLeft } from './mirror.ts';
import { withSpine } from './spine.ts';

export type Point = [number, number];
/** x, y, width, height. */
export type Rect = [number, number, number, number];

export interface Places {
  width: number;
  height: number;
  boxes: Record<string, Rect>;
  frames: Record<string, Rect>;
  /** The course of each line, by `lineKey`. */
  lines: Record<string, Point[]>;
}

const OPTIONS = {
  'elk.algorithm': 'layered',
  'elk.direction': 'DOWN',
  'elk.edgeRouting': 'ORTHOGONAL',
  'elk.hierarchyHandling': 'INCLUDE_CHILDREN',
  'elk.layered.thoroughness': '50',
  'elk.layered.nodePlacement.strategy': 'NETWORK_SIMPLEX',
  'elk.layered.compaction.postCompaction.strategy': 'EDGE_LENGTH',
  'elk.layered.spacing.nodeNodeBetweenLayers': '16',
  'elk.spacing.nodeNode': '14',
  'elk.spacing.edgeEdge': '8',
  'elk.spacing.edgeNode': '10',
};
/** Room at the top of a frame for its name. */
const PADDING = { titled: '[top=28,left=10,bottom=10,right=10]', plain: '[top=10,left=10,bottom=10,right=10]' };

const round = (value: number) => Math.round(value * 2) / 2;

export async function layOut(graph: Graph, elk: ELK): Promise<Places> {
  const framed = new Set(graph.frames.flatMap((frame) => frame.members));
  const fed = new Set(graph.edges.map((edge) => edge.to));
  const boxes = graph.nodes.map((node) => ({ id: node.id, ...boxSize(node, !fed.has(node.id)) }));
  const input: ElkNode = {
    id: 'root',
    layoutOptions: OPTIONS,
    children: [
      ...boxes.filter((box) => !framed.has(box.id)),
      ...graph.frames.map((frame) => ({
        id: frame.id,
        layoutOptions: { 'elk.padding': frame.title ? PADDING.titled : PADDING.plain },
        children: boxes.filter((box) => frame.members.includes(box.id)),
      })),
    ],
    edges: graph.lines.map((line, at) => ({
      id: `line${at}`,
      sources: [line.from],
      targets: [line.to],
      layoutOptions: {
        ...(line.main && { 'elk.layered.priority.straightness': '10' }),
        // a line that goes forward points down; a feedback line is the one that goes up
        ...(!line.edges.some((edge) => edge.feedback) && { 'elk.layered.priority.direction': '10' }),
      },
    })),
  };
  const main = new Set(graph.lines.flatMap((line, at) => (line.main ? [`line${at}`] : [])));
  const first = await elk.layout(structuredClone(input));
  const root = await elk.layout(withSpine(input, first, main));

  const places: Places = { width: round(root.width!), height: round(root.height!), boxes: {}, frames: {}, lines: {} };
  /** Where the children of a node count from. */
  const origins = new Map<string, Point>();
  const nodes: ElkNode[] = [];
  const walk = (node: ElkNode, x: number, y: number) => {
    origins.set(node.id, [x, y]);
    nodes.push(node);
    for (const child of node.children ?? []) {
      const into = child.children ? places.frames : places.boxes;
      into[child.id] = [round(x + child.x!), round(y + child.y!), round(child.width!), round(child.height!)];
      walk(child, x + child.x!, y + child.y!);
    }
  };
  walk(root, 0, 0);
  for (const node of nodes)
    for (const edge of (node.edges ?? []) as (ElkExtendedEdge & { container?: string })[]) {
      const [x, y] = origins.get(edge.container ?? node.id)!;
      const line = graph.lines[Number(edge.id.slice('line'.length))]!;
      places.lines[lineKey(line)] = (edge.sections ?? []).flatMap((section) =>
        [section.startPoint, ...(section.bendPoints ?? []), section.endPoint].map((point): Point => [
          round(x + point.x),
          round(y + point.y),
        ]),
      );
    }
  return mainAtLeft(places, [...new Set(graph.lines.flatMap((line) => (line.main ? [line.from, line.to] : [])))]);
}
