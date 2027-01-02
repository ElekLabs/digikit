import { expect, test } from 'vitest';
import type { Topology, TopologyNode } from '@digi/devices/topology';
import { signalPath } from '../src/path/columns.ts';

const node = (id: string, more: Partial<TopologyNode> = {}): TopologyNode => ({
  id,
  name: id,
  tracks: id.startsWith('track.') ? ['digital'] : [],
  owner: 'stock',
  analog: false,
  checked: true,
  ...more,
});
const edge = (from: string, to: string, checked = true) => ({ from, to, checked });

const path = ['track.machine', 'track.drive', 'track.amp', 'track.pan', 'send.delay', 'master.mixer', 'master.output'];
const one: Topology = {
  nodes: [
    node('track.machine', { part: 'track.machine' }),
    node('track.drive', { part: 'track.drive', setBy: 'Routing' }),
    node('track.amp', { part: 'track.amp' }),
    node('track.pan', { part: 'track.amp' }),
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
    edge('master.mixer', 'master.output', false),
  ],
  paths: { digital: path },
};

test('a track is in the track, sends and master columns, in the order of its path', () => {
  const { columns, across } = signalPath(one, 'digital');
  expect(columns.map((column) => [column.id, column.steps.map((step) => step.node.id)])).toEqual([
    ['track', path.slice(0, 4)],
    ['sends', ['send.delay']],
    ['master', ['master.mixer', 'master.output']],
  ]);
  // the lines inside a column belong to its boxes, and an unchecked one stays unchecked
  expect(across.map((line) => `${line.from} ${line.to}`)).toEqual([
    'track.pan send.delay',
    'track.pan master.mixer',
    'send.delay master.mixer',
  ]);
  expect(columns[2]!.steps[0]!.next).toMatchObject({ checked: false });
});

test('the source and the first step of each part are tall, the other track steps low', () => {
  const [track, sends] = signalPath(one, 'digital').columns;
  expect(track!.steps.map((step) => step.low)).toEqual([false, true, false, true]);
  expect(sends!.steps[0]!.low).toBe(false);
});

test('a kind without a path has no columns', () => {
  expect(signalPath(one, 'fx').columns).toEqual([]);
});
