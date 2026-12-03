import { expect, test } from 'vitest';
import { currentSection } from '../src/settings/settings-sections';

test('the current section is the last one whose top has passed the reading line', () => {
  const ids = ['a', 'b', 'c'];
  expect(currentSection(ids, [20, 300, 600], 48)).toBe('a');
  expect(currentSection(ids, [-260, 20, 320], 48)).toBe('b');
  expect(currentSection(ids, [-700, -400, 40], 48)).toBe('c');
  expect(currentSection(ids, [200, 500, 800], 48)).toBe('a');
});
