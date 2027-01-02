import { expect, test } from 'vitest';
import type { TopologyNode } from '@digi/devices/topology';
import { namesOf } from '../src/path/names.ts';

const node = (id: string, name: string, more: Partial<TopologyNode> = {}): TopologyNode => ({
  id,
  name,
  kind: 'filter',
  tracks: [],
  owner: 'stock',
  analog: false,
  proof: 'firmware',
  ...more,
});

test('a name that two steps share says where each stands; another stays as it is', () => {
  const name = namesOf([
    node('a', 'Overdrive', { tracks: ['digital'], stage: 'tracks' }),
    node('b', 'Overdrive', { stage: 'master' }),
    node('c', 'Overdrive', { analog: true }),
    node('d', 'Delay', { stage: 'sends' }),
  ]);
  expect(['a', 'b', 'c', 'd', 'gone'].map(name)).toEqual([
    'Overdrive (track)',
    'Overdrive (master)',
    'Overdrive (Analog FX block)',
    'Delay',
    'gone',
  ]);
});
