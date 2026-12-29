import { expect, test } from 'vitest';
import {
  WHOLE_MAP,
  crumbs,
  goInto,
  goOut,
  withinAtlas,
  type MapFocus,
  type MapTarget,
} from '../../src/explore/map/map-focus';
import { atlas, key, names } from './code-map-fixture';

const known = atlas();
const filter = known.find(key('sharc', 16))!;
const processor: MapFocus = { level: 'processor', cpu: 'sharc' };
const block: MapFocus = { level: 'block', cpu: 'sharc', block: 0 };
const open: MapFocus = { level: 'function', cpu: 'sharc', block: 0, entry: 0x10 };
const tile: MapTarget = { kind: 'function', of: filter };

test.each<[MapFocus, MapTarget, MapFocus]>([
  [WHOLE_MAP, { kind: 'processor', cpu: 'sharc' }, processor],
  [WHOLE_MAP, { kind: 'block', cpu: 'sharc', block: 0 }, block],
  // from outside, a tile is a way into its block
  [WHOLE_MAP, tile, block],
  [processor, tile, block],
  [block, tile, open],
  [open, tile, open],
])('going into %j by %j', (from, target, to) => {
  expect(goInto(from, target)).toEqual(to);
});

test('going out takes one level at a time, and stays at the whole map', () => {
  const way: MapFocus[] = [open];
  while (way.at(-1)!.level !== 'map') way.push(goOut(way.at(-1)!));
  expect(way).toEqual([open, block, processor, WHOLE_MAP]);
  expect(goOut(WHOLE_MAP)).toEqual(WHOLE_MAP);
});

test.each<[string, MapFocus, MapFocus]>([
  ['a lost function', { ...open, entry: 0x999 }, block],
  ['a lost block', { ...block, block: 9 }, processor],
  ['a function that moved to another block', { ...open, block: 1 }, open],
])('%s', (_name, focus, kept) => {
  expect(withinAtlas(focus, known)).toEqual(kept);
});

test('the crumbs name the way', () => {
  const way = crumbs(open, known, names);
  expect(way.map((crumb) => crumb.label)).toEqual(['All code', 'DSP', 'around Demo filter', 'Demo filter']);
  expect(way.map((crumb) => crumb.focus)).toEqual([WHOLE_MAP, processor, block, open]);
});
