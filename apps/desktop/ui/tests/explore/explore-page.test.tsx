// @vitest-environment happy-dom
// The Explore page over a fake index: search, the keyboard, a function page, the profiler's way in, the way there
// from the sidebar and back, and the link to the older catalog.
import { createComponent, createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, expect, test, vi } from 'vitest';
import { createFakeExplore, FAKE_RELEASES } from '@digi/workbench-core/host/fake-firmware-index.ts';
import type { FirmwareExploreHost } from '@digi/workbench-core/host/firmware-index.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import ExplorePage, { type ExploreRequest } from '../../src/explore/ExplorePage';
import type { Page } from '../../src/page-core';
import Navigation from '../../src/shell/Navigation';
import { createReturnPoint } from '../../src/shell/return-point';

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

const sha256 = FAKE_RELEASES[0].sha256;

function mount(options: { noMain?: boolean; filler?: number } = {}, change: Partial<FirmwareExploreHost> = {}) {
  const host = {
    symbols: {
      explore: { ...createFakeExplore(options), ...change },
      profiles: async () => [],
      catalogFrame: () => new Promise<string>(() => {}),
    },
  } as unknown as Host;
  const [request, setRequest] = createSignal<ExploreRequest>();
  const back = vi.fn();
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () =>
      createComponent(ExplorePage, {
        shown: true,
        host,
        get request() {
          return request();
        },
        imageFor: () => Promise.resolve(undefined),
        settings: () => {},
        get returnTo() {
          return request() ? 'Profile' : undefined;
        },
        back,
      }),
    root,
  );
  cleanups.push(() => {
    dispose();
    root.remove();
  });

  const selectors: Record<string, string> = {
    button: 'button:not([role])',
    heading: 'h2',
    combobox: 'select',
    searchbox: 'input[type="search"]',
    region: 'section[aria-label]',
    article: 'article',
    list: 'ol[aria-label]',
  };
  /** By role and accessible name (its start, so that a badge may follow). */
  const all = (role: string, name?: string) =>
    Array.from(root.querySelectorAll<HTMLElement>(selectors[role] ?? `[role="${role}"]`)).filter((element) => {
      const label = element.getAttribute('aria-label') ?? element.textContent;
      return name === undefined || label.startsWith(name);
    });
  const get = (role: string, name?: string) => {
    const found = all(role, name);
    expect(found, `${role} ${name ?? ''}`).toHaveLength(1);
    return found[0];
  };
  const find = (role: string, name?: string) => vi.waitFor(() => get(role, name));
  async function explore() {
    return (await find('searchbox', 'Search firmware')) as HTMLInputElement;
  }
  async function search(text: string) {
    const field = await explore();
    field.value = text;
    field.dispatchEvent(new InputEvent('input', { bubbles: true }));
    return field;
  }
  const key = (element: Element, name: string) =>
    element.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true }));
  const focused = () => document.activeElement!;
  const details = () => get('article', 'Details').textContent;
  return { all, get, find, explore, search, key, focused, details, setRequest, back };
}

test('without a search the whole list is there, and nothing is open', async () => {
  const page = mount({ filler: 500 });
  await page.explore();
  await page.find('group', 'Parameters 7');
  page.get('group', 'DSP 506');
  expect(page.details()).toBe('Select a parameter or a function.');
  // only the rows on screen are in the document
  expect(page.all('option').length).toBeLessThan(60);

  const first = page.all('option')[0];
  first.focus();
  page.key(first, 'End');
  await vi.waitFor(() => expect(page.focused().textContent).toContain('a01f30'));
  expect(page.focused().getAttribute('aria-posinset')).toBe(page.focused().getAttribute('aria-setsize'));
  page.key(page.focused(), 'Enter');
  await page.find('heading', 'FUN_a01f30');

  // back from the catalog, the list is where it was
  page.get('button', 'Open the old catalog').click();
  page.get('button', 'Back to Explore').click();
  await page.explore();
  expect(page.details()).toContain('FUN_a01f30');
  await vi.waitFor(() => expect(page.all('option', 'FUN_a01f30')[0]?.getAttribute('aria-selected')).toBe('true'));
  expect(page.get('option', 'FUN_a01f30').getAttribute('tabindex')).toBe('0');
});

test('rows that did not come say why until Try again brings them', async () => {
  const fake = createFakeExplore({ filler: 500 });
  let broken = false;
  const page = mount(
    {},
    {
      list: async (release, query) => {
        if (broken && query.offset) throw new Error('the database is gone');
        return fake.list(release, query);
      },
    },
  );
  await page.explore();
  await page.find('group', 'DSP 506');
  broken = true;
  const first = page.all('option')[0];
  first.focus();
  page.key(first, 'End');
  await vi.waitFor(() => expect(page.get('alert').textContent).toContain('the database is gone'));
  broken = false;
  page.get('button', 'Try again').click();
  await vi.waitFor(() => expect(page.all('alert')).toHaveLength(0));
  await vi.waitFor(() => expect(page.focused().textContent).toContain('a01f30'));
});

test('a clicked row takes the tab stop, also where a click gives no focus', async () => {
  const page = mount();
  await page.search('cutoff');
  (await page.find('option', 'Demo cutoff')).click();
  await vi.waitFor(() => expect(page.get('option', 'Demo cutoff').getAttribute('tabindex')).toBe('0'));
  expect(page.all('option').filter((option) => option.getAttribute('tabindex') === '0')).toHaveLength(1);
});

test('results are grouped, and the keyboard moves through them and opens one', async () => {
  const page = mount();
  const field = await page.search('cutoff');
  await page.find('group', 'Parameters 1');
  page.get('group', 'DSP');
  page.get('group', 'Main processor');

  field.focus();
  page.key(field, 'ArrowDown');
  expect(page.focused().textContent).toContain('Demo · Amount');
  // then the declared names, and after them the one from a finding
  page.key(page.focused(), 'PageDown');
  page.key(page.focused(), 'Home');
  for (let step = 0; step < 3; step++) page.key(page.focused(), 'ArrowDown');
  expect(page.focused().textContent).toContain('Demo cutoff');
  page.key(page.focused(), 'Enter');
  await page.find('heading', 'Demo cutoff');
  expect(page.get('option', 'Demo cutoff').getAttribute('aria-selected')).toBe('true');
  // only one option is in the tab order
  expect(page.all('option').filter((option) => option.getAttribute('tabindex') === '0')).toHaveLength(1);
  page.key(page.focused(), 'Escape');
  expect(page.focused()).toBe(field);
});

test('a function page links onward and counts what is unknown', async () => {
  const page = mount();
  await page.search('cutoff');
  (await page.find('option', 'Demo cutoff')).click();
  await page.find('heading', 'Demo cutoff');
  expect(page.details()).toContain('3 calls with unknown target');
  expect(page.details()).toContain('call to 0x100f00, outside known functions');
  expect(page.details()).toContain('64 instructions per call, in its own code (estimate)');
  // the AI note is folded away, and says that nothing checked it
  const note = Array.from(document.querySelectorAll<HTMLDetailsElement>('article details')).find((item) =>
    item.textContent.startsWith('Not checked'),
  )!;
  expect([note.open, note.textContent]).toEqual([false, expect.stringContaining('Not checkeddemo mixer')]);

  page.get('button', 'Demo block').click();
  await page.find('heading', 'Demo block');
  expect(page.details()).toContain('No caller found.');

  (await page.find('option', 'Demo cutoff')).click();
  await page.find('heading', 'Demo cutoff');
  page.get('button', 'matching function').click();
  await vi.waitFor(() =>
    expect((page.get('combobox', 'Firmware') as HTMLSelectElement).value).toBe(FAKE_RELEASES[1].sha256),
  );
  await page.find('heading', 'Demo cutoff');
});

test('a page of the main processor has no row that it could never fill', async () => {
  const page = mount();
  await page.search('sender');
  (await page.find('option', 'Demo sender')).click();
  await page.find('heading', 'Demo sender');
  expect(page.details()).not.toMatch(/Reads|Responds to|Cost/);
  expect(page.details()).toContain('Some calls through a register are not in this list.');
});

test('a missing database is named with its command, and the other one still answers', async () => {
  const page = mount({ noMain: true });
  await page.search('demo');
  const notice = await page.find('region', 'Main processor database');
  expect(notice.textContent).toContain('fw build --device dt2 --firmware 1.17 --core main');
  await page.find('group', 'DSP');
  expect(page.all('group', 'Main processor')).toHaveLength(0);
});

test('a request for a function opens its page with the way back', async () => {
  const page = mount();
  page.setRequest({ view: 'function', sha256, cpu: 'sharc', entry: 0x100200 });
  await page.find('heading', 'Demo cutoff');
  page.get('button', 'Back to Profile').click();
  expect(page.back).toHaveBeenCalledOnce();
});

test('observed responses stand beside loads, and draw the path to the sound', async () => {
  const page = mount();
  await page.search('cutoff');
  (await page.find('option', 'Demo cutoff')).click();
  await page.find('heading', 'Demo cutoff');
  const path = page.get('list', 'Path from the parameter').textContent;
  expect(path).toMatch(/Demo page.*frame.*this function.*Demo knob value.*2\.4 ms.*Demo filter.*the sound/);
  expect(page.details()).toContain('seen in one test');
  // five of the signal parameters show, the rest is folded away
  expect(page.details()).toContain('changes the signal of');
  expect(page.details()).toContain('1 more');

  // it both reads it and was seen to respond to it
  page.all('button', 'Demo · Amount')[0].click();
  await page.find('heading', 'Demo · Amount');
  expect(page.details()).toMatch(/Read by.*Demo cutoff.*Works it out.*1\.5 ms.*Demo filter.*Changes the sound/);
  // the parameter has its own path, and a function opened from it draws the same one
  expect(page.get('list', 'Path from the parameter').textContent).toMatch(/Demo page.*the sound/);
  page.all('button', 'Demo filter')[0].click();
  await page.find('heading', 'Demo filter');
  expect(page.get('list', 'Path from the parameter').textContent).toContain('this function');
});

test('results of an earlier query or release open nothing', async () => {
  const fake = createFakeExplore();
  let held = false;
  const page = mount(
    {},
    { list: (release, query) => (held ? new Promise<never>(() => {}) : fake.list(release, query)) },
  );
  const field = await page.search('cutoff');
  await page.find('option', 'Demo cutoff');

  held = true;
  field.value = 'cutoff block';
  field.dispatchEvent(new InputEvent('input', { bubbles: true }));
  const old = page.get('option', 'Demo cutoff');
  expect(old.getAttribute('aria-disabled')).toBe('true');
  old.click();
  page.key(field, 'Enter');
  expect(page.details()).toContain('Select a parameter');

  const release = page.get('combobox', 'Firmware') as HTMLSelectElement;
  release.value = FAKE_RELEASES[1].sha256;
  release.dispatchEvent(new Event('change', { bubbles: true }));
  await vi.waitFor(() => expect(page.all('option', 'Demo cutoff')).toHaveLength(0));
});

test('a database that stops being readable while open shows its banner, not an empty result', async () => {
  const fake = createFakeExplore();
  let broken = false;
  const page = mount(
    {},
    {
      list: async (release, query) => {
        const found = await fake.list(release, query);
        if (!broken) return found;
        const databases = found.databases.map((database) =>
          database.cpu === 'sharc'
            ? { ...database, state: 'unreadable' as const, message: 'Cannot read it.', command: null }
            : database,
        );
        const sections = found.sections.map((section) => ({ ...section, count: 0 }));
        return { ...found, sections, rows: [], databases };
      },
    },
  );
  const field = await page.search('cutoff');
  await page.find('option', 'Demo cutoff');
  expect(page.all('region', 'DSP database')).toHaveLength(0);

  broken = true;
  field.value = 'cutoff ';
  field.dispatchEvent(new InputEvent('input', { bubbles: true }));
  const banner = await page.find('region', 'DSP database');
  expect(banner.textContent).toContain('Check Again');
  expect(page.get('listbox', 'Results').textContent).not.toContain('Nothing found.');
});

test('the catalog asked for from outside has the way back there, and the one opened here leads to Explore', async () => {
  const page = mount();
  page.setRequest({ view: 'catalog', sha256 });
  page.get('button', 'Back to Profile').click();
  expect(page.back).toHaveBeenCalledOnce();
  page.setRequest({ view: 'function', sha256, cpu: 'sharc', entry: 0x100200 });
  page.get('button', 'Open the old catalog').click();
  expect(page.all('button', 'Back to Profile')).toHaveLength(0);
  page.get('button', 'Back to Explore').click();
  await page.find('searchbox', 'Search firmware');
});

test('the page opens from the sidebar and from a link, and Back returns to where the link was', async () => {
  const host = {
    symbols: { explore: createFakeExplore(), profiles: async () => [] },
  } as unknown as Host;
  const root = document.createElement('div');
  document.body.append(root);
  const [page, setPage] = createSignal<Page>('run');
  const [request, setRequest] = createSignal<ExploreRequest>();
  const returnPoint = createReturnPoint({ page, setPage, subject: () => 'one target', frame: (run) => run() });
  const dispose = render(
    () => [
      createComponent(Navigation, {
        open: true,
        get page() {
          return page();
        },
        modules: [],
        moduleId: '',
        explore: true,
        onNavigate: setPage,
        onOpenModule: () => {},
        onToggle: () => {},
        onAbout: () => {},
      }),
      createComponent(ExplorePage, {
        get shown() {
          return page() === 'explore';
        },
        host,
        get request() {
          return request();
        },
        imageFor: () => Promise.resolve(undefined),
        settings: () => {},
        get returnTo() {
          return returnPoint.label();
        },
        back: returnPoint.back,
      }),
    ],
    root,
  );
  cleanups.push(() => {
    dispose();
    root.remove();
  });
  const shown = () => !!root.querySelector('input[type="search"]');

  root.querySelector<HTMLButtonElement>('.side[aria-label="Explore"]')!.click();
  expect(shown()).toBe(true);
  root.querySelector<HTMLButtonElement>('.side[aria-label="Device"]')!.click();
  expect(shown()).toBe(false);

  // a link in a named place, as the shell follows it
  const place = document.createElement('aside');
  place.dataset.place = 'Log';
  const link = document.createElement('button');
  place.append(link);
  root.append(place);
  returnPoint.follow(link, 'explore');
  setRequest({ view: 'function', sha256, cpu: 'sharc', entry: 0x100200 });
  setPage('explore');
  await vi.waitFor(() => expect(root.querySelector('article h2')?.textContent).toContain('Demo cutoff'));
  [...root.querySelectorAll('button')].find((button) => button.textContent === 'Back to Log')!.click();
  expect(shown()).toBe(false);
  expect(document.activeElement).toBe(link);
});
