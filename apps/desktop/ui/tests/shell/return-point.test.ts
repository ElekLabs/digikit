// @vitest-environment happy-dom
import { afterEach, expect, test } from 'vitest';
import { createReturnPoint } from '../../src/shell/return-point';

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
  point.follow(link, 'firmware');
  expect(point.label()).toBe('Profile');
  leave();
  list.scrollTop = 0;
  point.back();
  expect([page(), list.scrollTop, document.activeElement]).toEqual(['run', 120, link]);
  expect(point.label()).toBeUndefined();
});

test('a link that was read again is found by what it links', () => {
  const { point, list, link } = workbench();
  point.follow(link, 'firmware');
  list.innerHTML = '<button data-link="cf:1">tick</button>';
  point.back();
  expect(document.activeElement).toBe(list.firstElementChild);
});

test('there is no way back from outside a named place, from the destination, or once it is dropped', () => {
  const { point, link, leave } = workbench();
  point.follow(document.body, 'firmware');
  expect(point.label()).toBeUndefined();
  point.follow(link, 'firmware');
  point.drop();
  expect(point.label()).toBeUndefined();
  leave();
  point.follow(link, 'firmware');
  expect(point.label()).toBeUndefined();
});
