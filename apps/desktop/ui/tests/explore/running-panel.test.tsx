// @vitest-environment happy-dom
// "Running now" on the Explore page, over a real `LiveRun` with a made-up source.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, expect, test, vi } from 'vitest';
import { createFakeExplore, FAKE_RELEASES } from '@digi/workbench-core/host/fake-firmware-index.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import ExploreView from '../../src/explore/ExploreView';
import { createExploration, type Exploration } from '../../src/explore/exploration';
import { unmeasuredPlaces, type MapScene } from '../../src/explore/map/map-scene';
import { fakeRunning } from './running-fixture';

const release = FAKE_RELEASES[0].sha256;
const SENDER = 0x900100;
const PAGE = 0x900200;

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

function mount() {
  const live = fakeRunning(release);
  let scene: MapScene | undefined;
  let exploration!: Exploration;
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(() => {
    exploration = createExploration({ host: createFakeExplore(), liveRun: live.run, imageFor: async () => undefined });
    return createComponent(ExploreView, {
      exploration,
      createMapView: (_surface, events) => {
        events.resized({ width: 800, height: 500 });
        return { show: (next) => (scene = next), zoom: () => {}, destroy: () => {} };
      },
    });
  }, root);
  cleanups.push(() => {
    dispose();
    root.remove();
  });
  const button = (name: string) => [...root.querySelectorAll('button')].find((item) => item.textContent === name);
  const options = () => [...root.querySelectorAll('[role="option"]')].map((item) => item.textContent);
  const text = () => root.textContent;
  const window = async (entries: number[]) => {
    live.world.ran = entries.map((entry) => ({ entry, samples: 100 }));
    live.elapse();
  };
  return { root, live, button, options, text, window, scene: () => scene, exploration: () => exploration };
}

test('the list shows what ran, the page says it of the open function, and switching off ends the measurement', async () => {
  const page = mount();
  await vi.waitFor(() => expect(page.options().length).toBeGreaterThan(2));
  expect(page.button('Show cost')).toBeUndefined();

  page.button('Running now')!.click();
  await vi.waitFor(() => expect(page.live.run.state().name).toBe('measuring'));
  await page.window([SENDER]);
  await vi.waitFor(() => expect(page.options()).toEqual([expect.stringContaining('Demo sender')]));
  expect(page.text()).toContain('1 function of the main processor ran in the last second.');

  page.root.querySelector<HTMLButtonElement>('[role="option"]')!.click();
  await vi.waitFor(() => expect(page.live.world.watched).toBe(SENDER));
  page.button('Show cost')!.click();
  await vi.waitFor(() => expect(page.live.world.costs).toBe(true));
  await page.window([SENDER]);
  await vi.waitFor(() => expect(page.text()).toContain('10.0 % of the instructions'));
  expect(page.options()).toEqual([expect.stringContaining('10.0 %')]);
  expect(page.text()).toContain('Called 3 times');
  expect(page.text()).toContain('Demo page · 2');

  page.button('Running now')!.click();
  await vi.waitFor(() => expect(page.live.run.state().name).toBe('idle'));
  await vi.waitFor(() => expect(page.options().length).toBeGreaterThan(2));
  expect(page.text()).not.toContain('Called 3 times');
});

test('the map lights what ran, and a failure says why', async () => {
  const page = mount();
  page.button('Map')!.click();
  await vi.waitFor(() => expect(page.scene()).toBeDefined());

  page.live.world.refuses = 'The profiler is in use.';
  page.button('Running now')!.click();
  await vi.waitFor(() => expect(page.text()).toContain('The measurement failed: The profiler is in use.'));
  expect(page.button('Running now')!.getAttribute('aria-pressed')).toBe('false');

  page.live.world.refuses = undefined;
  page.button('Running now')!.click();
  await vi.waitFor(() => expect(page.live.run.state().name).toBe('measuring'));
  expect(page.root.querySelector('select')!.disabled).toBe(true);
  await page.window([SENDER]);
  const sender = functionKey({ release, cpu: 'coldfire', entry: SENDER });
  await vi.waitFor(() => expect(page.scene()!.highlight!.lights.get(sender)).toMatchObject({ kind: 'ran' }));
  // the DSP is not measured: its place says so, not that nothing ran there
  expect(unmeasuredPlaces(page.scene()!.picture, page.scene()!.highlight)).toMatchObject([
    { target: { kind: 'processor', cpu: 'sharc' } },
  ]);
  expect(page.root.querySelector('.code-map-legend')!.textContent).toContain('not measured');
});

test('the list keeps its order while the pointer is in it', async () => {
  const page = mount();
  await vi.waitFor(() => expect(page.options().length).toBeGreaterThan(2));
  page.button('Running now')!.click();
  await vi.waitFor(() => expect(page.live.run.state().name).toBe('measuring'));
  page.button('Show cost')!.click();
  await vi.waitFor(() => expect(page.live.world.costs).toBe(true));
  const costing = async (sender: number, other: number) => {
    page.live.world.ran = [
      { entry: SENDER, samples: sender },
      { entry: PAGE, samples: other },
    ];
    page.live.elapse();
  };
  const first = () => page.options()[0];
  await costing(500, 100);
  await vi.waitFor(() => expect(first()).toContain('Demo sender'));

  const list = page.root.querySelector('[role="listbox"]')!;
  list.dispatchEvent(new PointerEvent('pointerenter'));
  await costing(0, 900);
  await vi.waitFor(() => expect(page.options()[1]).toContain('50.0 %'));
  expect(first()).toContain('Demo sender');

  list.dispatchEvent(new PointerEvent('pointerleave'));
  await vi.waitFor(() => expect(first()).toContain('Demo page'));
});

test('what runs counts only for its own release: another one keeps its list and offers the way there', async () => {
  const page = mount();
  await vi.waitFor(() => expect(page.options().length).toBeGreaterThan(2));
  const own = page.options();
  page.live.world.release = FAKE_RELEASES[1].sha256;
  page.button('Running now')!.click();
  await vi.waitFor(() => expect(page.live.run.state().name).toBe('measuring'));
  await page.window([SENDER]);
  await vi.waitFor(() => expect(page.text()).toContain('The target runs another release than the one shown here.'));
  expect(page.options()).toEqual(own);

  [...page.root.querySelectorAll<HTMLButtonElement>('[role="option"]')]
    .find((item) => item.textContent.includes('Demo sender'))!
    .click();
  await vi.waitFor(() => expect(page.text()).toContain('Not known: the target runs another release.'));
  expect(page.live.world.watched).toBeUndefined();

  const offered = [...page.root.querySelectorAll('button')].find((item) => item.textContent.startsWith('Show Dig'))!;
  offered.click();
  await vi.waitFor(() => expect(page.exploration().release()).toBe(FAKE_RELEASES[1].sha256));
  await vi.waitFor(() => expect(page.text()).toContain('ran in the last second.'));
});
