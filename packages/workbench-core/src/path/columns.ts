// The signal path of one track as columns of boxes: track, sends, master. Order and names come from the topology.
import type { TopologyEdge, Topology, TopologyNode } from '@digi/devices/topology';

export interface PathStep {
  node: TopologyNode;
  /** A small step of the track, drawn low. */
  low: boolean;
  /** The line to the next box of the column, where the topology has one. */
  next?: TopologyEdge;
}

export interface PathColumn {
  id: 'track' | 'sends' | 'master';
  title: string;
  steps: PathStep[];
}

export interface Path {
  columns: PathColumn[];
  /** The lines that are not between a box and the next one of its column. */
  across: TopologyEdge[];
}

const titles = { track: 'Track', sends: 'Sends', master: 'Master' } as const;

/** The column of a node, from the first word of its id. */
function columnOf(node: TopologyNode): PathColumn['id'] {
  if (node.id.startsWith('master.')) return 'master';
  return node.tracks.length ? 'track' : 'sends';
}

/**
 * The tall steps of a track are its source and, for each part with knobs, its first step that no routing knob
 * moves: machine, filter and amp. The others are low.
 */
function isLow(node: TopologyNode, before: TopologyNode[]): boolean {
  if (!before.length) return false;
  return !!node.setBy || !node.part || before.some((other) => !other.setBy && other.part === node.part);
}

export function signalPath(topology: Topology, kind: string): Path {
  const nodes = (topology.paths[kind] ?? []).flatMap((id) => topology.nodes.find((node) => node.id === id) ?? []);
  const shown = new Set(nodes.map((node) => node.id));
  const drawn = topology.edges.filter((edge) => shown.has(edge.from) && shown.has(edge.to));
  const inColumn = new Set<TopologyEdge>();
  const columns = (['track', 'sends', 'master'] as const).flatMap((id) => {
    const members = nodes.filter((node) => columnOf(node) === id);
    const steps = members.map((node, at): PathStep => {
      const after = members[at + 1];
      const next = after && drawn.find((edge) => edge.from === node.id && edge.to === after.id);
      if (next) inColumn.add(next);
      const low = id === 'track' && isLow(node, members.slice(0, at));
      return { node, low, next };
    });
    return steps.length ? [{ id, title: titles[id], steps }] : [];
  });
  return { columns, across: drawn.filter((edge) => !inColumn.has(edge)) };
}
