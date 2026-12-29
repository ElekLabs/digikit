// What the map draws of a picture and how the pointer and the keys move over it: no canvas needed.
import { expect, test } from 'vitest';
import { layoutTiles } from '../../src/explore/map/layout-tiles';
import { HOME, panBy, projection, toPicture, zoomAt } from '../../src/explore/map/map-camera';
import { cursorItems, neighbour, type Direction } from '../../src/explore/map/map-cursor';
import { WHOLE_MAP } from '../../src/explore/map/map-focus';
import { fitted, labelsFor, shortTitle } from '../../src/explore/map/map-labels';
import { dimmedBy, linksOf, type MapFilters } from '../../src/explore/map/map-scene';
import { atlas, key, names } from './code-map-fixture';

const known = atlas();
const size = { width: 800, height: 500 };
const whole = layoutTiles(known, WHOLE_MAP, size, names);

test.each<[string, MapFilters, string[]]>([
  ['nothing', { namedOnly: false }, []],
  ['one processor', { namedOnly: false, cpu: 'sharc' }, [key('coldfire', 256), key('coldfire', 512)]],
  ['named only', { namedOnly: true }, [key('sharc', 32), key('sharc', 64), key('coldfire', 512)]],
  [
    'what a text found',
    { namedOnly: false, matches: { sharc: [16], coldfire: [] } },
    [key('sharc', 32), key('sharc', 48), key('sharc', 64), key('coldfire', 256), key('coldfire', 512)],
  ],
])('asking for %s dims the rest', (_name, filters, dimmed) => {
  const dim = dimmedBy(filters);
  const found = whole.tiles.filter((tile) => dim(tile.of)).map((tile) => tile.key);
  expect(found.toSorted()).toEqual(dimmed.toSorted());
});

test('the lines go to callers and callees that are in the picture', () => {
  const block = layoutTiles(known, { level: 'block', cpu: 'sharc', block: 0 }, size, names);
  // the callee at 0x40 is in the other block
  expect(linksOf(known, block, key('sharc', 16)).map((link) => link.kind)).toEqual(['caller', 'callee']);
  expect(linksOf(known, whole, key('sharc', 16))).toHaveLength(3);
});

test('zooming keeps the point under the pointer and never leaves a part empty', () => {
  const at = (camera: typeof HOME) => toPicture(projection(camera, size, size), 200, 100);
  const zoomed = zoomAt(HOME, 4, 200, 100, size);
  expect(at(zoomed)).toEqual(at(HOME));
  expect(panBy(zoomed, 10_000, 10_000, size)).toEqual({ zoom: 4, x: 0, y: 0 });
  expect(panBy(zoomed, -10_000, -10_000, size)).toEqual({ zoom: 4, x: -2400, y: -1500 });
  expect(zoomAt(zoomed, 0.001, 200, 100, size)).toEqual(HOME);
  expect(zoomAt(HOME, 1000, 0, 0, size).zoom).toBe(40);
});

test('a name is cut to its place, and written only where there is room', () => {
  expect(fitted('voice_driver', 200)).toBe('voice_driver');
  expect(fitted('voice_driver', 50)).toBe('voice…');
  expect(fitted('voice_driver', 20)).toBe('');
  expect(shortTitle('~dsp.stage.fn.voice_driver')).toBe('~voice_driver');
  expect(shortTitle('source: derives slot')).toBe('source: derives slot');
  const map = projection(HOME, size, size);
  const texts = (unnamed: boolean) => labelsFor(whole, map, size, unnamed).map((label) => label.text);
  expect(texts(false)).not.toContain('FUN_20');
  expect(texts(true)).toContain('FUN_20');
  expect(texts(false)[0]).toBe('DSP · 4 functions');
});

test('the arrows move to the item that way, and stay at the edge', () => {
  const grid = [0, 1, 2, 3].map((i) => ({ x: (i % 2) * 10, y: Math.floor(i / 2) * 10, w: 10, h: 10 }));
  const moves: [number, Direction, number][] = [
    [0, 'ArrowRight', 1],
    [1, 'ArrowDown', 3],
    [3, 'ArrowLeft', 2],
    [2, 'ArrowUp', 0],
    [0, 'ArrowLeft', 0],
  ];
  for (const [from, direction, to] of moves) expect(neighbour(grid, from, direction), direction).toBe(to);
});

test('the keyboard is on blocks from outside and on functions from inside', () => {
  expect(cursorItems(whole, WHOLE_MAP).map((item) => item.label)).toEqual([
    'around Demo filter, 3 functions',
    'near 40, 1 functions',
    'Card, 2 functions',
  ]);
  const focus = { level: 'block', cpu: 'sharc', block: 1 } as const;
  const block = layoutTiles(known, focus, size, names);
  expect(cursorItems(block, focus).map((item) => item.label)).toEqual(['FUN_40, address 40']);
});
