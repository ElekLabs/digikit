import { expect, test } from 'vitest';
import { risers, type Line } from '../src/path/risers.ts';

const line = (from: string, to: string, column: [number, number] = [0, 1]): Line => ({ from, to, column });
const lanes = (lines: Line[]) =>
  risers(lines).map((own) => own.map((riser) => `${riser.gap}:${riser.lane}/${riser.of}`));

test('one box that alone feeds its targets fans out on one riser', () => {
  expect(lanes([line('a', 'x'), line('a', 'y'), line('a', 'z')])).toEqual([['0:0/1'], ['0:0/1'], ['0:0/1']]);
});

test('lines share a riser when they have the same target, and only then', () => {
  expect(
    lanes([line('a', 'mix', [1, 2]), line('b', 'mix', [1, 2]), line('a', 'main', [1, 2]), line('c', 'main', [1, 2])]),
  ).toEqual([['1:0/2'], ['1:0/2'], ['1:1/2'], ['1:1/2']]);
});

test('a line that passes a column has a riser in both gaps, apart from the lines to other targets', () => {
  const [far, other, near] = lanes([line('a', 'main', [0, 2]), line('a', 'x'), line('b', 'mix', [1, 2])]);
  expect(far).toEqual(['0:0/1', '1:0/2']);
  expect(other).toEqual(['0:0/1']);
  expect(near).toEqual(['1:1/2']);
});
