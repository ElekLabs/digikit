// The pure logic of the bottom dock (apps/desktop/ui/src/layout/dock-core.ts).
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { DOCK_MIN_PX, clampDock, dockAt, dockMax, parseDock, startDock } from '../../src/layout/dock-core.ts';

test('a saved height is used when it is a positive number', () => {
  assert.equal(parseDock('240'), 240);
  for (const bad of [null, undefined, '', 'x', '0', '-5', 'Infinity'])
    assert.equal(parseDock(bad), undefined, String(bad));
});

test('the dock keeps its minimum and may fill the whole work area, no more', () => {
  assert.equal(clampDock(10, 600), DOCK_MIN_PX);
  assert.equal(clampDock(5000, 600), 600);
  assert.equal(dockMax(600), 600);
  assert.equal(clampDock(300, 600), 300);
  // a work area shorter than the minimum: the minimum wins
  assert.equal(dockMax(60), DOCK_MIN_PX);
});

test('the default is 30% of the work area, kept in range', () => {
  assert.equal(startDock(undefined, 600), 180);
  assert.equal(startDock(undefined, 200), DOCK_MIN_PX);
  assert.equal(startDock(2000, 600), 600);
  assert.equal(startDock(200, 600), 200);
});

test('the pointer sets the height from the bottom edge', () => {
  assert.equal(dockAt(400, 860, 800), 460);
  assert.equal(dockAt(850, 860, 800), DOCK_MIN_PX);
  assert.equal(dockAt(0, 860, 800), 800);
});
