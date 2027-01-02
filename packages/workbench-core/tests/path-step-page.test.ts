import { expect, test } from 'vitest';
import { stepPage } from '../src/path/step-page.ts';
import { sourcesOf } from '../src/path/sources.ts';

const node = (id: string, name: string, proof: 'firmware' | 'manual' = 'firmware') => ({
  id,
  name,
  kind: 'filter' as const,
  tracks: ['digital'],
  owner: 'stock' as const,
  analog: false,
  proof,
});
const topology = {
  readOn: '1.17',
  nodes: [node('a', 'Machine'), node('send.b', 'Delay'), node('c', 'Filter', 'manual')],
  edges: [{ from: 'in', to: 'send.b', proof: 'firmware' as const }],
  paths: { digital: ['a', 'send.b'] },
  inputPaths: { in: ['in', 'send.b'] },
};
topology.nodes.push(node('in', 'Line in'));
const edges = [
  { from: 'a', to: 'send.b', proof: 'firmware' as const },
  { from: 'c', to: 'send.b', proof: 'firmware' as const, feedback: true },
];
const frames = [{ id: 'frame', members: ['send.b'], chain: false, group: 'sends' as const }];
const input = { topology, shown: new Set(['a', 'send.b', 'c']), edges, frames };

test('the page names the release that a fact was read on, and the step that a line goes back to', () => {
  expect(stepPage(input, 'a')?.facts).toEqual([
    'A step of the Elektron firmware.',
    'To: Delay',
    'Read in the OS 1.17 firmware.',
  ]);
  expect(stepPage(input, 'c')?.facts).toEqual([
    'A step of the Elektron firmware.',
    'Back to Sends',
    'From the manual.',
  ]);
  expect(stepPage(input, 'nowhere')).toBeUndefined();
  // a source that feeds the step from outside the picture is said on its page
  expect(stepPage(input, 'send.b')?.facts).toContain('Also from: Line in');
});

test('a step lists its own sum and the shared ones, and else says why it has none', () => {
  const costs = {
    ofBlock: false,
    boxes: new Map([['a', 11.8]]),
    shared: [{ nodes: ['a', 'c'], value: 3 }],
    inBoxes: 14.8,
    notInBoxes: 0,
  };
  expect(stepPage({ ...input, costs }, 'a')?.load).toEqual([
    '11.8 % for this step, all tracks',
    '3.0 % together with Filter, all tracks',
  ]);
  expect(stepPage({ ...input, targetCounts: false }, 'a')?.noLoad).toBe('Not measured on a device yet.');
  expect(stepPage({ ...input, targetCounts: true }, 'a')?.noLoad).toBe('Not measured.');
});

test('the sources are the tracks with a path, numbered from 1, and then the inputs', () => {
  const groups = [
    { kind: 'midi', count: 1, name: 'M{n}' },
    { kind: 'digital', count: 2, name: 'Track {n}' },
  ];
  expect(sourcesOf(groups, topology).map((source) => source.name)).toEqual(['Track 1', 'Track 2', 'Line in']);
});
