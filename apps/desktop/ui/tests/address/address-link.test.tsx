// @vitest-environment happy-dom
import { createComponent, createSignal } from 'solid-js';
import { createFunctionLocator, type Resolution } from '../../src/address/function-locator';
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

function mount(shown: { address: CodeAddress }, links?: AddressLinks, fallback?: { title: string; open(): void }) {
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () =>
      createComponent(AddressLinksContext.Provider, {
        value: links,
        get children() {
          return createComponent(AddressLink, {
            get address() {
              return shown.address;
            },
            fallback,
          });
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
  const root = mount(
    { address: { cpu: 'cf', addr: 0x100c, release } },
    { resolve: (_code, show) => show({ state: 'found', at }), openFunction },
  );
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
  const links: AddressLinks = { resolve: (_code, show) => show({ state: 'no-database' }), openFunction: vi.fn() };
  const root = mount({ address: { cpu: 'cf', addr: 0x100c, name: 'gain: tick+0x4' } }, links);
  expect(root.querySelector('.address-open')).toBeNull();
  expect(root.querySelector<HTMLElement>('.address-text')!.title).toContain('no firmware database');
  expect(root.querySelector('.address-text')!.textContent).toBe('gain: tick+0x4');
  root.querySelector<HTMLButtonElement>('button[aria-label="Copy address 0x100c"]')!.click();
  expect(writeText).toHaveBeenCalledWith('0x100c');
  vi.unstubAllGlobals();
});

test('another view is offered where the database has no page', () => {
  const open = vi.fn();
  const root = mount({ address: { cpu: 'sharc', addr: 0x100 } }, undefined, { title: 'Open in catalog', open });
  root.querySelector<HTMLButtonElement>('.address-open')!.click();
  expect(open).toHaveBeenCalledOnce();
});

test('an answer about the address shown before is not shown for the next one', () => {
  const asked: ((answer: Resolution) => void)[] = [];
  const [address, setAddress] = createSignal<CodeAddress>({ cpu: 'cf', addr: 0x100c, release });
  const links: AddressLinks = { resolve: (_code, show) => void asked.push(show), openFunction: vi.fn() };
  const shown = {
    get address() {
      return address();
    },
  };
  const root = mount(shown, links);
  setAddress({ cpu: 'cf', addr: 0x2000, release });
  asked[0]({ state: 'found', at });
  expect(root.querySelector('.address-open')).toBeNull();
  expect(root.querySelector('.address-text')!.textContent).toBe('0x2000');
});

test('a link on screen is resolved again once a database was built', async () => {
  let built = false;
  const locator = createFunctionLocator({
    locate: async () => [built ? { state: 'found', ...at.function } : { state: 'no-database' }],
  });
  const links: AddressLinks = { resolve: locator.resolve, openFunction: vi.fn() };
  const root = mount({ address: { cpu: 'cf', addr: 0x100c, release } }, links);
  await vi.waitFor(() =>
    expect(root.querySelector<HTMLElement>('.address-text')?.title).toContain('no firmware database'),
  );
  built = true;
  locator.forget();
  await vi.waitFor(() => expect(root.querySelector('.address-open')?.textContent).toBe('Demo sender+0xc'));
});
