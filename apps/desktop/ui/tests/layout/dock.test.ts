// The pure logic of the bottom dock (apps/desktop/ui/src/layout/dock-core.ts).
import assert from 'node:assert/strict';
import { test } from 'vitest';
import {
  DOCK_MIN_PX,
  PAGE_MIN_PX,
  clampDock,
  dockAt,
  dockBasis,
  dockMax,
  parseDock,
} from '../../src/layout/dock-core.ts';

test('a saved height is used when it is a positive number', () => {
  assert.equal(parseDock('240'), 240);
  for (const bad of [null, undefined, '', 'x', '0', '-5', 'Infinity'])
    assert.equal(parseDock(bad), undefined, String(bad));
});

test('the dock leaves the page its minimum and keeps its own', () => {
  assert.equal(dockMax(900), 900 - PAGE_MIN_PX);
  assert.equal(clampDock(5000, 900), 900 - PAGE_MIN_PX);
  assert.equal(clampDock(10, 900), DOCK_MIN_PX);
  assert.equal(clampDock(300, 900), 300);
  // a work area too short for both: the dock keeps its minimum
  assert.equal(dockMax(PAGE_MIN_PX + 10), DOCK_MIN_PX);
});

test('without a saved height the dock takes a third of the work area, with one it takes that', () => {
  assert.equal(dockBasis(undefined), `${100 / 3}%`);
  assert.equal(dockBasis(240), '240px');
});

test('the pointer sets the height from the bottom edge, within the limits', () => {
  assert.equal(dockAt(400, 860, 800), 460);
  assert.equal(dockAt(850, 860, 800), DOCK_MIN_PX);
  assert.equal(dockAt(0, 860, 800), 800 - PAGE_MIN_PX);
});
