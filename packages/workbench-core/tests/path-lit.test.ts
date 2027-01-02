import { expect, test } from 'vitest';
import { litBy } from '../src/path/lit.ts';

const line = (from: string, to: string, ...edges: string[]) => ({
  from,
  to,
  main: false,
  edges: edges.map((edge) => {
    const [a, b] = edge.split('>');
    return { from: a!, to: b!, proof: 'firmware' as const };
  }),
});

const lines = [
  line('sends', 'mix', 'delay>mix', 'reverb>mix'),
  line('delay', 'reverb', 'delay>reverb'),
  line('input', 'mix', 'input>mix'),
];

test('a box lights its own lines, those of its frame, and the boxes at their other ends', () => {
  const { lines: found, boxes } = litBy(lines, 'delay');
  expect([...found]).toEqual(lines.slice(0, 2));
  expect([...boxes].toSorted()).toEqual(['delay', 'mix', 'reverb']);
});

test('the target of a frame lights every box that feeds it through the line', () => {
  expect([...litBy(lines, 'mix').boxes].toSorted()).toEqual(['delay', 'input', 'mix', 'reverb']);
});
