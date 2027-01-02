// What the signal path of one kind of track shows: its nodes, the frames around them and the lines between them.
// All of it comes from the topology; no device and no node is named here.
import type { Topology, TopologyEdge, TopologyNode } from '@digi/devices/topology';
import { framesOf, type Frame } from './frames.ts';
import { linesOf, type Line } from './lines.ts';

export interface Graph {
  /** The nodes of the path in its order, then the inputs that feed it. */
  nodes: TopologyNode[];
  frames: Frame[];
  lines: Line[];
  /** The edges that the lines stand for, those that go back too. */
  edges: TopologyEdge[];
}

export function graphOf(topology: Topology, kind: string): Graph {
  const byId = new Map(topology.nodes.map((node) => [node.id, node]));
  const path = (topology.paths[kind] ?? []).flatMap((id) => byId.get(id) ?? []);
  const onPath = new Set(path.map((node) => node.id));
  /** The inputs: nodes that nothing feeds and that feed the path. */
  const inputs = topology.nodes.filter(
    (node) =>
      !node.tracks.length &&
      !onPath.has(node.id) &&
      !topology.edges.some((edge) => edge.to === node.id) &&
      topology.edges.some((edge) => edge.from === node.id && onPath.has(edge.to)),
  );
  const nodes = [...path, ...inputs];
  const shown = new Set(nodes.map((node) => node.id));
  const edges = topology.edges.filter((edge) => shown.has(edge.from) && shown.has(edge.to));
  const frames = framesOf(path, edges);
  return { nodes, frames, lines: linesOf(nodes, [...onPath], frames, edges), edges };
}
