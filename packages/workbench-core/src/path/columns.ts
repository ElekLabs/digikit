// The signal path of one track as columns of boxes: track, sends, master. Order and names come from the topology.
import type { TopologyEdge, Topology, TopologyNode } from '@digi/devices/topology';
import { risers, type Riser } from './risers.ts';

export interface PathStep {
  node: TopologyNode;
  /** A small step of a track, or a source beside the path. */
  low: boolean;
  /** The line to the next box of the column, where the topology has one. */
  next?: TopologyEdge;
  /** For a source beside the path, such as an input: where it goes. */
  into?: string;
  /** The name that stands over this step and the ones after it. */
  heading?: string;
}

export interface PathColumn {
  id: 'track' | 'sends' | 'master';
  title: string;
  steps: PathStep[];
}

export interface Path {
  columns: PathColumn[];
  /** The lines that are not between a box and the next one of its column. Feedback lines are left out. */
  across: (TopologyEdge & { risers: Riser[] })[];
}

const titles = { track: 'Track', sends: 'Sends', master: 'Master' } as const;

/** The column of a node of a path, from the first word of its id. */
function columnOf(node: TopologyNode): PathColumn['id'] {
  if (node.id.startsWith('master.')) return 'master';
  return node.tracks.length ? 'track' : 'sends';
}

/** The analog effects that all tracks share stand together under this name. */
const ANALOG_BLOCK = 'Analog FX block';
const inBlock = (node: TopologyNode) => node.analog && columnOf(node) === 'sends';

/** The tall steps of a track: its source, and the step that its part of knobs is named after. */
const isTall = (node: TopologyNode, at: number) => at === 0 || !!node.part?.startsWith(node.id);

export function signalPath(topology: Topology, kind: string): Path {
  const node = (id: string) => topology.nodes.find((candidate) => candidate.id === id);
  const nodes = (topology.paths[kind] ?? []).flatMap((id) => node(id) ?? []);
  const shown = new Set(nodes.map(({ id }) => id));
  const drawn = topology.edges.filter((edge) => !edge.feedback && shown.has(edge.from) && shown.has(edge.to));
  const inColumn = new Set<TopologyEdge>();
  /** The inputs: nodes that nothing feeds and that feed the path. They stand at the foot of the column they enter. */
  const sources = topology.nodes
    .filter((source) => !source.tracks.length && !topology.edges.some((edge) => edge.to === source.id))
    .flatMap((source) => {
      const targets = topology.edges.flatMap((edge) =>
        edge.from === source.id && shown.has(edge.to) ? (node(edge.to) ?? []) : [],
      );
      if (!targets.length) return [];
      const names = targets.map((target) => {
        if (inBlock(target)) return ANALOG_BLOCK;
        return columnOf(target) === 'sends' ? 'sends' : target.name;
      });
      return [{ node: source, column: columnOf(targets[0]!), into: `into ${[...new Set(names)].join(', ')}` }];
    });
  const columns = (['track', 'sends', 'master'] as const).flatMap((id) => {
    const members = nodes.filter((member) => columnOf(member) === id);
    const steps = members.map((member, at): PathStep => {
      const after = members[at + 1];
      const next = after && drawn.find((edge) => edge.from === member.id && edge.to === after.id);
      if (next) inColumn.add(next);
      const heading = inBlock(member) && !(at && inBlock(members[at - 1]!)) ? ANALOG_BLOCK : undefined;
      return { node: member, low: id === 'track' && !isTall(member, at), next, heading };
    });
    if (!steps.length) return [];
    const beside = sources.filter((source) => source.column === id);
    return [
      { id, title: titles[id], steps: [...steps, ...beside.map(({ node, into }) => ({ node, into, low: true }))] },
    ];
  });
  const across = drawn.filter((edge) => !inColumn.has(edge));
  const columnAt = (id: string) => columns.findIndex((column) => column.steps.some((step) => step.node.id === id));
  const up = risers(across.map((edge) => ({ ...edge, column: [columnAt(edge.from), columnAt(edge.to)] })));
  return { columns, across: across.map((edge, at) => ({ ...edge, risers: up[at]! })) };
}
