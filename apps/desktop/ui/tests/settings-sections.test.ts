import { expect, test } from 'vitest';
import { activeSection } from '../src/settings/settings-sections';

const ids = ['a', 'b', 'c'];
const state = (scrollTop: number, tops = [0, 300, 600]) => ({
  tops,
  scrollTop,
  viewportHeight: 400,
  scrollHeight: 1000,
});

test('the active section is the last one whose heading has passed a line a quarter down the viewport', () => {
  expect(activeSection(ids, state(0))).toBe('a');
  expect(activeSection(ids, state(150))).toBe('a');
  expect(activeSection(ids, state(210))).toBe('b');
  expect(activeSection(ids, state(510))).toBe('c');
});

test('at the very bottom the last section is active, even when short sections never reach the line', () => {
  expect(activeSection(ids, state(600, [0, 700, 850]))).toBe('c');
  expect(activeSection(ids, state(400, [0, 700, 850]))).toBe('a');
});

test('a section whose heading is not measured is never the active one', () => {
  expect(activeSection(ids, state(510, [0, 300]))).toBe('b');
  expect(activeSection(ids, state(510, []))).toBe('a');
});
