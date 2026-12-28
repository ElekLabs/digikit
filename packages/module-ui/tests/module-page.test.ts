// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest';
import {
  createMemoryModuleChannel,
  definePage,
  isModulePage,
  modulePageIcon,
  type ModulePageProps,
} from '../src/index.ts';
import { schema } from './schema.ts';

const Page = () => null;

describe('module page definitions', () => {
  it('keeps what definePage was given, adds the mount and recognises it', () => {
    const page = definePage({ id: 'test/typed', api: 1, Page });
    expect(page).toMatchObject({ id: 'test/typed', api: 1 });
    expect(typeof page.mount).toBe('function');
    expect(isModulePage(page)).toBe(true);
  });
  it('refuses another api version, a missing id, Page or mount, and a value that is no page', () => {
    const mount = () => () => {};
    expect(isModulePage({ id: 'test/typed', api: 2, Page, mount })).toBe(false);
    expect(isModulePage({ api: 1, Page, mount })).toBe(false);
    expect(isModulePage({ id: 'test/typed', api: 1, mount })).toBe(false);
    expect(isModulePage({ id: 'test/typed', api: 1, Page })).toBe(false);
    expect(isModulePage(undefined)).toBe(false);
    expect(isModulePage('page')).toBe(false);
  });
  it('gives no icon for a page without one, and for a value that is no short string', () => {
    for (const icon of [undefined, null, '', 7, ['M2 2H14'], { toString: () => 'M2 2H14' }, 'M'.repeat(2000)])
      expect(modulePageIcon({ icon })).toBeUndefined();
    expect(modulePageIcon(undefined)).toBeUndefined();
  });
  it('gives a string of at most the length limit unchanged, and none longer', () => {
    const longest = 'M'.repeat(1024);
    expect(modulePageIcon({ icon: 'M2 2H14' })).toBe('M2 2H14');
    expect(modulePageIcon({ icon: longest })).toBe(longest);
    expect(modulePageIcon({ icon: `${longest}M` })).toBeUndefined();
  });
  it('mounts the page into an element with a client of the channel and unmounts it', () => {
    let props: ModulePageProps | undefined;
    const page = definePage({
      id: 'test/typed',
      api: 1,
      Page: (p) => {
        props = p;
        const el = document.createElement('p');
        el.textContent = 'hello';
        return el;
      },
    });
    const host = document.createElement('div');
    const dispose = page.mount(host, createMemoryModuleChannel(schema).channel);
    expect(host.textContent).toBe('hello');
    expect(typeof props?.client.settings).toBe('function');
    dispose();
    expect(host.textContent).toBe('');
  });
});
