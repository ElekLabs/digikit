// @vitest-environment happy-dom
import { topologies } from '@digi/devices/topology';
import { pictureOf } from '@digi/workbench-core/path/picture.ts';
import { createComponent, createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, expect, test } from 'vitest';
import type { ExploreItem, Exploration } from '../../src/explore/exploration';
import PathPicture from '../../src/explore/path/PathPicture';

const picture = pictureOf(topologies['digitakt-ii'], 'digitakt-ii', 'digital')!;

let dispose: (() => void) | undefined;
afterEach(() => {
  dispose?.();
  document.body.replaceChildren();
});

function mount() {
  const [item, setItem] = createSignal<ExploreItem>();
  const exploration = {
    item,
    open: setItem,
    close: () => setItem(undefined),
    path: { costs: () => undefined, modulesAt: () => [], nameOf: () => undefined },
  } as unknown as Exploration;
  dispose = render(() => createComponent(PathPicture, { exploration, picture }), document.body);
}

const box = (id: string) => document.querySelector<HTMLButtonElement>(`[data-node="${id}"]`)!;
const line = (name: string) => document.querySelector(`[data-line="${name}"]`)!;
const places = () => [...document.querySelectorAll('[data-node]')].map((el) => String(el.getAttribute('style')));

test('selecting a box lights what it is connected with, dims the rest and moves nothing', () => {
  mount();
  const before = places();
  box('send.delay').click();
  expect(box('send.delay').getAttribute('aria-pressed')).toBe('true');
  expect([...box('send.chorus').classList]).not.toContain('dim');
  expect([...box('track.machine').classList]).toContain('dim');
  expect([...line('send.chorus send.delay').classList]).toContain('lit');
  expect([...line('track.machine track.bit_reduction').classList]).toContain('dim');
  expect(places()).toEqual(before);
});

test('the picture is one stop for Tab, and an arrow moves to the next box', () => {
  mount();
  const stops = () => [...document.querySelectorAll<HTMLElement>('[data-node][tabindex="0"]')];
  expect(stops().map((el) => el.dataset.node)).toEqual(['track.machine']);
  box('track.machine').focus();
  box('track.machine').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
  expect((document.activeElement as HTMLElement).dataset.node).toBe('track.bit_reduction');
});

test('a screen reader hears the boxes of a frame inside its group', () => {
  mount();
  const group = document.querySelector('[role="group"][aria-label="Sends"]')!;
  expect(group.contains(box('send.delay'))).toBe(true);
  expect(group.contains(box('track.machine'))).toBe(false);
});
