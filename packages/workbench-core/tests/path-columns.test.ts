import { expect, test } from 'vitest';
import type { Topology, TopologyEdge, TopologyNode } from '@digi/devices/topology';
import { signalPath } from '../src/path/columns.ts';

const node = (id: string, more: Partial<TopologyNode> = {}): TopologyNode => ({
  id,
  name: id,
  tracks: id.startsWith('track.') ? ['digital'] : [],
  owner: 'stock',
  analog: false,
  proof: 'firmware',
  ...more,
});
const edge = (from: string, to: string, more: Partial<TopologyEdge> = {}): TopologyEdge => ({
  from,
  to,
  proof: 'firmware',
  ...more,
});

const path = ['track.machine', 'track.drive', 'track.amp', 'track.pan', 'send.delay', 'master.mixer', 'master.output'];
const one: Topology = {
  nodes: [
    node('track.machine', { part: 'track.machine' }),
    node('track.drive', { part: 'track.sends' }),
    node('track.amp', { part: 'track.amp_sends' }),
    node('track.pan', { part: 'track.amp_sends' }),
    node('send.delay'),
    node('master.mixer'),
    node('master.output'),
    node('input.lr'),
  ],
  edges: [
    edge('track.machine', 'track.drive'),
    edge('track.drive', 'track.amp'),
    edge('track.amp', 'track.pan'),
    edge('track.pan', 'send.delay'),
    edge('track.pan', 'master.mixer'),
    edge('send.delay', 'master.mixer'),
    edge('input.lr', 'master.mixer'),
    edge('master.mixer', 'master.output', { proof: 'none' }),
    edge('master.output', 'send.delay', { feedback: true }),
  ],
  paths: { digital: path },
};

test('a track is in the track, sends and master columns, in the order of its path', () => {
  const { columns, across } = signalPath(one, 'digital');
  expect(columns.map((column) => [column.id, column.steps.map((step) => step.node.id)])).toEqual([
    ['track', path.slice(0, 4)],
    ['sends', ['send.delay']],
    // an input stands at the foot of the column that it enters
    ['master', ['master.mixer', 'master.output', 'input.lr']],
  ]);
  // the lines inside a column belong to its boxes, and an unchecked one stays unchecked
  expect(across.map((line) => `${line.from} ${line.to}`)).toEqual([
    'track.pan send.delay',
    'track.pan master.mixer',
    'send.delay master.mixer',
  ]);
  expect(columns[2]!.steps[0]!.next).toMatchObject({ proof: 'none' });
  expect(columns[2]!.steps[2]!.into).toBe('into master.mixer');
});

test('the source and the steps that name their part of knobs are tall, the other track steps low', () => {
  const [track, sends] = signalPath(one, 'digital').columns;
  expect(track!.steps.map((step) => step.low)).toEqual([false, true, false, true]);
  expect(sends!.steps[0]!.low).toBe(false);
});

test('a kind without a path has no columns', () => {
  expect(signalPath(one, 'fx').columns).toEqual([]);
});

test('a source names the targets of its lines, not the column that it stands in', () => {
  const feeding: Topology = {
    nodes: [...one.nodes, node('fx.drive', { analog: true })],
    edges: [...one.edges, edge('input.lr', 'fx.drive')],
    paths: { digital: ['track.pan', 'fx.drive', 'master.mixer'] },
  };
  const steps = signalPath(feeding, 'digital').columns.flatMap((column) => column.steps);
  expect(steps.find((step) => step.into)!.into).toBe('into master.mixer, Analog FX block');
});
