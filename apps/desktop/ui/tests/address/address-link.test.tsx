// @vitest-environment happy-dom
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, expect, test, vi } from 'vitest';
import type { CodeAddress } from '@digi/dk-session/code-address';
import { AddressLinksContext, type AddressLinks } from '../../src/address/address-links';
import AddressLink from '../../src/address/AddressLink';

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

const release = 'a'.repeat(64);
const at = {
  release,
  function: {
    cpu: 'coldfire' as const,
    entry: 0x1000,
    offset: 12,
    name: 'Demo sender',
    label: null,
    nameSource: 'declared',
    mark: 'sure' as const,
    carriedFrom: null,
  },
};

function mount(address: CodeAddress, links?: AddressLinks, fallback?: { title: string; open(): void }) {
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () =>
      createComponent(AddressLinksContext.Provider, {
        value: links,
        get children() {
          return createComponent(AddressLink, { address, fallback });
        },
      }),
    root,
  );
  cleanups.push(() => {
    dispose();
    root.remove();
  });
  return root;
}

test('an address with a page is a link named after its function, with the offset', async () => {
  const openFunction = vi.fn();
  const root = mount({ cpu: 'cf', addr: 0x100c, release }, { find: async () => at, openFunction });
  const link = await vi.waitFor(() => {
    const found = root.querySelector<HTMLButtonElement>('.address-open');
    expect(found).not.toBeNull();
    return found!;
  });
  expect([link.textContent, link.title]).toEqual(['Demo sender+0xc', 'Open Demo sender+0xc · 0x100c']);
  link.click();
  expect(openFunction).toHaveBeenCalledWith(at, link);
});

test('without a page it is text, and the raw address can still be copied', async () => {
  const writeText = vi.fn(() => Promise.resolve());
  vi.stubGlobal('navigator', { clipboard: { writeText } });
  const links = { find: async () => undefined, openFunction: vi.fn() };
  const root = mount({ cpu: 'cf', addr: 0x100c, name: 'gain: tick+0x4' }, links);
  await Promise.resolve();
  expect(root.querySelector('.address-open')).toBeNull();
  expect(root.querySelector('.address-text')!.textContent).toBe('gain: tick+0x4');
  root.querySelector<HTMLButtonElement>('button[aria-label="Copy address 0x100c"]')!.click();
  expect(writeText).toHaveBeenCalledWith('0x100c');
  vi.unstubAllGlobals();
});

test('another view is offered where the database has no page', () => {
  const open = vi.fn();
  const root = mount({ cpu: 'sharc', addr: 0x100 }, undefined, { title: 'Open in catalog', open });
  root.querySelector<HTMLButtonElement>('.address-open')!.click();
  expect(open).toHaveBeenCalledOnce();
});
