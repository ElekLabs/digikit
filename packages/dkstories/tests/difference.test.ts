import assert from 'node:assert/strict';
import { test } from 'vitest';
import { difference } from '../preview/diff.ts';

const px = (...lit: boolean[]) =>
  new Uint8ClampedArray(lit.flatMap((l) => (l ? [255, 255, 255, 255] : [0, 0, 0, 255])));

test('a pixel lit in only one image counts and gets its own colour; agreed pixels do not count', () => {
  const d = difference(px(true, true, false, false), px(true, false, true, false));
  assert.equal(d.count, 2);
  assert.deepEqual(Array.from(d.pixels.subarray(4, 8)), [60, 120, 255, 255]);
  assert.deepEqual(Array.from(d.pixels.subarray(8, 12)), [255, 70, 70, 255]);
});
