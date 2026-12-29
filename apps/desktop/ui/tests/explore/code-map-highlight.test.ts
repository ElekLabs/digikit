import type { FirmwareParameter, FirmwareResponder } from '@digi/workbench-core/host/firmware-index.ts';
import { expect, test } from 'vitest';
import { revealAt, runHighlight } from '../../src/explore/map/highlight';

const responder = (entry: number, firstMs: number | null): FirmwareResponder => ({
  cpu: 'sharc',
  entry,
  name: null,
  label: null,
  nameSource: null,
  mark: null,
  carriedFrom: null,
  firstMs,
});

const parameter = (derives: FirmwareResponder[], signal: FirmwareResponder[]): FirmwareParameter => ({
  id: 'Demo/Amount@1',
  page: 'Demo',
  name: 'Amount',
  scope: 'track',
  short: null,
  alias: null,
  readers: [],
  readersNote: null,
  derives,
  signal,
  respondsNote: null,
  path: null,
});

test('functions light in the order of their first response, the unmeasured last', () => {
  const made = runHighlight(
    parameter([responder(1, 2), responder(2, null)], [responder(3, 0.353), responder(1, 9)]),
    'demo',
  );

  expect([...made.lights].map(([key, light]) => [key, light.kind, light.order])).toEqual([
    ['demo sharc 3', 'signal', 0],
    // seen both ways: working it out says more
    ['demo sharc 1', 'state', 1],
    ['demo sharc 2', 'state', 2],
  ]);
  expect(made.lights.get('demo sharc 3')!.note).toBe('its sound changes, first after 0.353 ms');
  expect(made.summary).toBe(
    'Demo · Amount: 2 functions work it out, 1 changes the sound. Seen in recorded emulator runs that changed this parameter.',
  );
});

test('a parameter that nothing was seen to respond to says so', () => {
  const made = runHighlight(parameter([], []), 'demo');
  expect(made.lights.size).toBe(0);
  expect(made.summary).toBe('Demo · Amount: no recorded run shows a response.');
});

test('a replay of many lights takes no longer than one of a few', () => {
  expect(revealAt(1, 3)).toBe(90);
  expect(revealAt(399, 400)).toBeLessThan(1600);
});
