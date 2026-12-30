// @vitest-environment happy-dom
import { createRoot, createSignal } from 'solid-js';
import { afterEach, expect, test } from 'vitest';
import { createReturnPoint } from '../../src/shell/return-point';

afterEach(() => document.body.replaceChildren());

function workbench() {
  document.body.innerHTML = '<aside data-place="Profile"><div><button data-link="cf:1">tick</button></div></aside>';
  let page = 'run';
  const [subject, setSubject] = createSignal('emulator, first start');
  const point = createReturnPoint({
    page: () => page,
    setPage: (next: string) => (page = next),
    subject,
    frame: (run) => run(),
  });
  const list = document.querySelector('div')!;
  const link = document.querySelector('button')!;
  return { point, list, link, setSubject, page: () => page, leave: () => (page = 'firmware') };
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

test('there is no way back from outside a named place or from the destination', () => {
  const { point, link, leave } = workbench();
  point.follow(link, 'firmware');
  point.follow(document.body, 'firmware');
  expect(point.label()).toBeUndefined();
  leave();
  point.follow(link, 'firmware');
  expect(point.label()).toBeUndefined();
});

test('another target, a reload or a closed target takes the way back with it', () => {
  createRoot((dispose) => {
    const { point, link, setSubject, page, leave } = workbench();
    point.follow(link, 'firmware');
    leave();
    setSubject('emulator, second start');
    expect(point.label()).toBeUndefined();
    point.back();
    expect(page()).toBe('firmware');
    dispose();
  });
});
