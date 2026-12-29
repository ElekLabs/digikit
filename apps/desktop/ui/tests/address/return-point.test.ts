// @vitest-environment happy-dom
import { afterEach, expect, test } from 'vitest';
import { createReturnPoint } from '../../src/address/return-point';

afterEach(() => document.body.replaceChildren());

function workbench() {
  document.body.innerHTML = '<aside data-place="Profile"><div><button data-link="cf:1">tick</button></div></aside>';
  let page = 'run';
  const point = createReturnPoint({
    page: () => page,
    setPage: (next: string) => (page = next),
    frame: (run) => run(),
  });
  const list = document.querySelector('div')!;
  const link = document.querySelector('button')!;
  return { point, list, link, page: () => page, leave: () => (page = 'firmware') };
}

test('back returns to the page, the scroll position and the link', () => {
  const { point, list, link, page, leave } = workbench();
  list.scrollTop = 120;
  point.remember(link);
  expect(point.label()).toBe('Profile');
  leave();
  list.scrollTop = 0;
  point.back();
  expect([page(), list.scrollTop, document.activeElement]).toEqual(['run', 120, link]);
  expect(point.label()).toBeUndefined();
});

test('a link that was read again is found by what it links', () => {
  const { point, list, link } = workbench();
  point.remember(link);
  list.innerHTML = '<button data-link="cf:1">tick</button>';
  point.back();
  expect(document.activeElement).toBe(list.firstElementChild);
});

test('a link outside a named place has no way back', () => {
  const { point } = workbench();
  point.remember(document.body);
  expect(point.label()).toBeUndefined();
});
