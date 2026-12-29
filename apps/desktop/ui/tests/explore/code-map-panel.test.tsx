// @vitest-environment happy-dom
// The map of the Explore page over the fake index, with a view that keeps the scene instead of drawing it.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, expect, test, vi } from 'vitest';
import { createFakeExplore, FAKE_RELEASES } from '@digi/workbench-core/host/fake-firmware-index.ts';
import ExploreView from '../../src/explore/ExploreView';
import { createExploration, type Exploration } from '../../src/explore/exploration';
import type { FirmwareExploreHost } from '@digi/workbench-core/host/firmware-index.ts';
import type { MapViewEvents } from '../../src/explore/map/map-view';
import type { MapScene } from '../../src/explore/map/map-scene';

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

async function mount(filler = 100, host: FirmwareExploreHost = createFakeExplore({ filler })) {
  let scene: MapScene | undefined;
  let events!: MapViewEvents;
  const destroy = vi.fn();
  let exploration!: Exploration;
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(() => {
    exploration = createExploration({ host, imageFor: async () => undefined });
    return createComponent(ExploreView, {
      exploration,
      createMapView: (_surface, given) => {
        events = given;
        given.resized({ width: 800, height: 500 });
        return { show: (next) => (scene = next), zoom: () => {}, destroy };
      },
    });
  }, root);
  cleanups.push(() => {
    dispose();
    root.remove();
  });

  const button = (name: string) =>
    [...root.querySelectorAll('button')].find(
      (item) => (item.getAttribute('aria-label') ?? item.textContent) === name,
    )!;
  button('Map').click();
  await vi.waitFor(() => expect(scene).toBeDefined());

  const surface = () => root.querySelector<HTMLElement>('[role="application"]')!;
  const crumbs = () => [...root.querySelectorAll('.code-map-crumbs li')].map((item) => item.textContent);
  const key = (name: string) =>
    surface().dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true }));
  const spoken = () => root.querySelector('p.code-map-spoken')!.textContent.trim();
  const page = () => root.querySelector('article[aria-label="Details"] h2')?.textContent;
  const block = () => scene!.picture.frames.find((frame) => frame.title === 'around ~Demo cutoff')!.target;
  const tile = (title: string) => scene!.picture.tiles.find((item) => item.of.title === title)!;
  return {
    root,
    hasScene: () => !!scene,
    exploration: () => exploration,
    button,
    surface,
    crumbs,
    key,
    spoken,
    page,
    block,
    tile,
    destroy,
    scene: () => scene!,
    events: () => events,
  };
}

test('click into a block and a function, its page beside the map with lines, and out again with Escape', async () => {
  const map = await mount();
  expect(map.crumbs()).toEqual(['All code']);

  map.events().picked(map.block());
  expect(map.crumbs()).toEqual(['All code', 'DSP', 'around ~Demo cutoff']);
  expect(map.scene().picture.frames).toHaveLength(1);

  map.events().picked({ kind: 'function', of: map.tile('Demo cutoff').of });
  await vi.waitFor(() => expect(map.page()).toContain('Demo cutoff'));
  expect(map.scene().selected).toMatchObject({ key: `${FAKE_RELEASES[0].sha256} sharc 1049088` });
  expect(map.scene().links.map((link) => link.kind)).toEqual(['caller', 'caller', 'callee']);

  map.key('Escape');
  expect(map.page()).toBeUndefined();
  expect(map.crumbs()).toEqual(['All code', 'DSP', 'around ~Demo cutoff']);
  map.key('Escape');
  map.events().out();
  expect(map.crumbs()).toEqual(['All code']);
});

test('the keyboard goes into the block it is on, and the list shows what the map selected', async () => {
  // only the made-up functions with a page of their own: one block per processor, all rows of the list on screen
  const map = await mount(0);
  map.surface().dispatchEvent(new FocusEvent('focus'));
  expect(map.spoken()).toBe('around ~Demo cutoff, 6 functions');
  map.key('ArrowRight');
  expect(map.spoken()).toBe('DemoPage, 2 functions');
  map.key('ArrowLeft');
  expect(map.scene().cursor).toBeDefined();
  map.key('Enter');
  expect(map.crumbs()).toHaveLength(3);
  map.key('Enter');
  await vi.waitFor(() => expect(map.page()).toBeDefined());
  const title = map.page()!;

  map.button('List').click();
  expect(map.destroy).toHaveBeenCalled();
  await vi.waitFor(() => expect(map.root.querySelector('[role="option"][aria-selected="true"]')).not.toBeNull());
  expect(map.page()).toBe(title);
});

test('a parameter lights what responded to it, and search and chips dim the rest', async () => {
  const map = await mount();
  const picker = map.root.querySelector('select')!;
  await vi.waitFor(() => expect(picker.options.length).toBeGreaterThan(1));
  picker.value = 'Demo/Amount@1';
  picker.dispatchEvent(new Event('change', { bubbles: true }));
  await vi.waitFor(() => expect(map.scene().highlight?.lights.size).toBe(4));
  expect(map.root.querySelector('.code-map-footer')!.textContent).toContain('3 functions work it out');
  const before = map.scene().replay;
  map.button('Turn the knob').click();
  expect(map.scene().replay).toBe(before + 1);

  map.button('Named only').click();
  expect(map.scene().dim(map.tile('Demo cutoff').of)).toBe(false);
  expect(map.scene().dim(map.tile('~envelope').of)).toBe(true);
  const field = map.root.querySelector<HTMLInputElement>('input[type="search"]')!;
  field.value = 'filter';
  field.dispatchEvent(new InputEvent('input', { bubbles: true }));
  await vi.waitFor(() => expect(map.scene().dim(map.tile('~Demo knob value').of)).toBe(true));
});

test('the list and back keep the parameter chosen on the map, and the map is asked for once', async () => {
  const fake = createFakeExplore({ filler: 100 });
  const codeMap = vi.fn(fake.codeMap);
  const map = await mount(100, { ...fake, codeMap });
  const picker = () => map.root.querySelector('select')!;
  await vi.waitFor(() => expect(picker().options.length).toBeGreaterThan(1));
  const choose = (id: string) => {
    picker().value = id;
    picker().dispatchEvent(new Event('change', { bubbles: true }));
  };
  // a parameter page is open, then another parameter is chosen on the map
  map.exploration().open({ kind: 'parameter', id: 'Demo/Amount@1' });
  await vi.waitFor(() => expect(picker().value).toBe('Demo/Amount@1'));
  choose('Demo/Depth@1');
  map.button('List').click();
  map.button('Map').click();
  await vi.waitFor(() => expect(picker().value).toBe('Demo/Depth@1'));
  expect(codeMap).toHaveBeenCalledTimes(2);
});

test('a database that is gone takes its map away', async () => {
  const fake = createFakeExplore({ filler: 100 });
  let gone = false;
  const databases = async (release: string) =>
    (await fake.databases(release)).map((found) => (gone ? { ...found, state: 'missing' as const } : found));
  // a page of the list says what the databases are, too
  const list: typeof fake.list = async (release, query) => ({
    ...(await fake.list(release, query)),
    databases: await databases(release),
  });
  const map = await mount(100, { ...fake, databases, list });
  gone = true;
  map.exploration().check();
  await vi.waitFor(() => expect(map.root.textContent).toContain('No database of this release is ready.'));
  expect(map.hasScene()).toBe(false);
});
