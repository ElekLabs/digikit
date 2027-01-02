// What the signal path of one source shows: the nodes that its sound can pass, the frames around them and the
// lines between them. All of it comes from the topology; no device and no node is named here.
import type { Topology, TopologyEdge, TopologyNode } from '@digi/devices/topology';
import { framesOf, type Frame } from './frames.ts';
import { linesOf, type Line } from './lines.ts';
import { pathOf } from './sources.ts';

export interface Graph {
  /** The nodes in signal order. */
  nodes: TopologyNode[];
  frames: Frame[];
  lines: Line[];
  /** The edges that the lines stand for, those that go back too. */
  edges: TopologyEdge[];
}

export function graphOf(topology: Topology, picture: string): Graph {
  const byId = new Map(topology.nodes.map((node) => [node.id, node]));
  const nodes = pathOf(topology, picture).flatMap((id) => byId.get(id) ?? []);
  const shown = new Set(nodes.map((node) => node.id));
  const edges = topology.edges.filter((edge) => shown.has(edge.from) && shown.has(edge.to));
  const frames = framesOf(nodes, edges);
  return { nodes, frames, lines: linesOf(nodes, frames, edges), edges };
}
