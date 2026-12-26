// @vitest-environment happy-dom

import { expect, test } from 'vitest';
import { createComponent, render } from 'solid-js/web';
import Reading from '../../src/profile/Reading';

test('a reading keeps its name and value in one item of the list', () => {
  const list = document.createElement('dl');
  render(
    () => [
      createComponent(Reading, { name: 'Firmware', children: '1.17' }),
      createComponent(Reading, { name: 'Instructions', children: '100,000' }),
    ],
    list,
  );
  expect([...list.children].map((item) => [...item.children].map((part) => part.textContent))).toEqual([
    ['Firmware', '1.17'],
    ['Instructions', '100,000'],
  ]);
});
