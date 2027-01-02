// The signal path of one track as columns of boxes: track, sends, master. Order and names come from the topology.
import type { TopologyEdge, Topology, TopologyNode } from '@digi/devices/topology';
import { framesOf, type Frame } from './frames.ts';
import { wiring, type Line } from './wiring.ts';

export interface PathStep {
  node: TopologyNode;
  /** A small step of a track, or a source beside the path. */
  low: boolean;
  /** The line to the next box of the column, where the topology has one. */
  next?: TopologyEdge;
  /** What the box says about its edges that no line shows. */
  note?: string;
}

export interface PathColumn {
  id: 'track' | 'sends' | 'master';
  title: string;
  steps: PathStep[];
}

export interface Path {
  columns: PathColumn[];
  frames: Frame[];
  /** The lines of the resting picture; an end is a box or a frame. */
  lines: Line[];
  /** Every edge between the boxes of the picture, each on its own. Feedback edges are left out. */
  edges: TopologyEdge[];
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
  /** The inputs: nodes that nothing feeds and that feed the path. They stand at the foot of the column they enter. */
  const inputs = topology.nodes.filter(
    (source) => !source.tracks.length && !topology.edges.some((edge) => edge.to === source.id),
  );
  const feeds = inputs.flatMap((source) => {
    const edges = topology.edges.filter((edge) => edge.from === source.id && shown.has(edge.to));
    return edges.length ? [{ node: source, edges }] : [];
  });
  const members = (['track', 'sends', 'master'] as const)
    .map((id) => ({ id, nodes: nodes.filter((member) => columnOf(member) === id) }))
    .filter((column) => column.nodes.length);
  const blockOf = (member: TopologyNode) => (inBlock(member) ? ANALOG_BLOCK : undefined);
  const frames = members.flatMap((column) => framesOf(column.nodes, drawn, blockOf));
  const { next, lines, skips } = wiring(
    members.map((column) => column.nodes.map(({ id }) => id)),
    frames,
    drawn,
  );

  const named = (id: string) => node(id)!.name;
  /** The words for the edges of a box that skip boxes of its column. */
  function skipNote({ id }: TopologyNode, column: TopologyNode[]) {
    const words = (skips.get(id) ?? []).map(({ to }) => {
      // past the boxes between, when the way through them is there too; else the box also feeds that one
      const between = column.slice(
        column.findIndex((n) => n.id === id) + 1,
        column.findIndex((n) => n.id === to),
      );
      const chain = [id, ...between.map((n) => n.id), to];
      const through = chain.slice(1).every((step, at) => next.get(chain[at]!)?.to === step);
      const framed = frames.some((frame) => frame.members.includes(id));
      return through && !framed ? `or past ${between.map((n) => n.name).join(', ')}` : `also into ${named(to)}`;
    });
    return words.length ? words.join(', ') : undefined;
  }
  /** Where an input goes, by the edges and not by the column that it stands in. */
  function intoNote(edges: TopologyEdge[]) {
    const names = edges.map(({ to }) => {
      const target = node(to)!;
      if (inBlock(target)) return ANALOG_BLOCK;
      return columnOf(target) === 'sends' ? 'sends' : target.name;
    });
    return `into ${[...new Set(names)].join(', ')}`;
  }

  const columns = members.map(({ id, nodes: column }) => {
    const steps = column.map((member, at): PathStep => {
      const low = id === 'track' && !isTall(member, at);
      return { node: member, low, next: next.get(member.id), note: skipNote(member, column) };
    });
    const beside = feeds.filter((feed) => columnOf(node(feed.edges[0]!.to)!) === id);
    for (const feed of beside) steps.push({ node: feed.node, low: true, note: intoNote(feed.edges) });
    return { id, title: titles[id], steps };
  });
  return { columns, frames, lines, edges: [...drawn, ...feeds.flatMap((feed) => feed.edges)] };
}
