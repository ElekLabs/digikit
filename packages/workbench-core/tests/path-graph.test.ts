import { expect, test } from 'vitest';
import { topologies, type Topology, type TopologyEdge, type TopologyNode } from '@digi/devices/topology';
import { graphOf, type Graph } from '../src/path/graph.ts';
import { picturesOf } from '../src/path/sources.ts';

const views = Object.entries(topologies).flatMap(([device, topology]) =>
  picturesOf(topology).map((source) => ({ device, source, topology })),
);

/** The boxes at one end of a line: a box, or the boxes of a frame that the line leaves or enters. */
function ends(graph: Graph, id: string, end: 'from' | 'to'): string[] {
  const frame = graph.frames.find((candidate) => candidate.id === id);
  if (!frame) return [id];
  if (!frame.chain) return frame.members;
  return end === 'from' ? frame.members.slice(-1) : frame.members.slice(0, 1);
}

test.each(views)('the lines show every edge of the picture and no other: $device, $source', ({ topology, source }) => {
  const graph = graphOf(topology, source);
  const shown = new Set(graph.nodes.map((node) => node.id));
  const claimed = graph.lines.flatMap((line) =>
    ends(graph, line.from, 'from').flatMap((a) => ends(graph, line.to, 'to').map((b) => `${a}>${b}`)),
  );
  const edges = topology.edges
    .filter((edge) => shown.has(edge.from) && shown.has(edge.to))
    .map((edge) => `${edge.from}>${edge.to}`);
  expect(claimed.toSorted()).toEqual(edges.toSorted());
});

const node = (id: string, more: Partial<TopologyNode> = {}): TopologyNode => ({
  id,
  name: id,
  kind: 'filter',
  tracks: id.startsWith('track.') ? ['digital'] : [],
  owner: 'stock',
  analog: false,
  proof: 'firmware',
  ...more,
});
const edge = (from: string, to: string): TopologyEdge => ({ from, to, proof: 'firmware' });

const path = [
  'track.pan',
  'send.delay',
  'send.reverb',
  'fx.drive',
  'fx.amp',
  'master.mixer',
  'master.compressor',
  'master.output',
];
const made: Topology = {
  readOn: '1.0',
  nodes: [...path.map((id) => node(id, { analog: id.startsWith('fx.') })), node('input.lr')],
  edges: [
    edge('track.pan', 'send.delay'),
    edge('track.pan', 'send.reverb'),
    edge('send.delay', 'send.reverb'),
    edge('send.delay', 'fx.drive'),
    edge('send.reverb', 'fx.drive'),
    edge('fx.drive', 'fx.amp'),
    edge('fx.amp', 'master.mixer'),
    edge('track.pan', 'master.mixer'),
    edge('input.lr', 'master.mixer'),
    edge('master.mixer', 'master.compressor'),
    edge('master.compressor', 'master.output'),
    edge('master.mixer', 'master.output'),
  ],
  paths: { digital: path },
  inputPaths: { 'input.lr': ['input.lr', 'master.mixer', 'master.compressor', 'master.output'] },
};

test('steps with shared lines and the shared analog effects stand in frames, each under its name', () => {
  const { frames, nodes } = graphOf(made, 'digital');
  expect(frames.map(({ group, members, chain }) => [group, members, chain])).toEqual([
    ['sends', ['send.delay', 'send.reverb'], false],
    ['analogFx', ['fx.drive', 'fx.amp'], true],
  ]);
  // what the sound of the track does not pass is not there
  expect(nodes.map((each) => each.id)).toEqual(path);
});

test("an input's picture is what its own sound passes", () => {
  expect(graphOf(made, 'input.lr').nodes.map((each) => each.id)).toEqual([
    'input.lr',
    'master.mixer',
    'master.compressor',
    'master.output',
  ]);
});

test('the main way leaves out the sends and the way past a step', () => {
  const main = graphOf(made, 'digital').lines.filter((line) => line.main);
  expect(main.map((line) => `${line.from}>${line.to}`).toSorted()).toEqual([
    'master.compressor>master.output',
    'master.mixer>master.compressor',
    'track.pan>master.mixer',
  ]);
});

test('a kind without a path has an empty picture', () => {
  expect(graphOf(made, 'fx')).toEqual({ nodes: [], frames: [], lines: [], edges: [] });
});

/** The nodes that no picture shows, by device, each with the reason. */
const unseen: Record<string, Record<string, string>> = {};

test.each(Object.entries(topologies))('every node is in a picture or named here with a reason: %s', (device, of) => {
  const seen = new Set(picturesOf(of).flatMap((source) => graphOf(of, source).nodes.map((each) => each.id)));
  expect(of.nodes.flatMap((each) => (seen.has(each.id) ? [] : [each.id]))).toEqual(Object.keys(unseen[device] ?? {}));
});
