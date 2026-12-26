// @vitest-environment happy-dom
// The contract of live module pages, over every module that ships a page (found by its folder, so a new one is covered without a list): the page
// keeps asking the device for what it shows, with no code of the module for it, and a closed page asks nothing.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createModuleClient, isModulePage, type ModuleChannel } from '@digi/module-ui';

const pages = import.meta.glob(
  ['../../../../../modules/*/*/*/workbench/index.tsx', '../../../../../tests/fixtures/modules/*/workbench/index.tsx'],
  { eager: true, import: 'default' },
);

/** A device that answers every query with an empty reply (all defaults) and every setting as unset, and notes each request. */
function quietDevice() {
  const asked: string[] = [];
  const unset = async () => ({ ok: true, value: undefined, revision: 0 }) as const;
  const channel: ModuleChannel = {
    describeSettings: async () => ({ name: 'contract', version: 1, settings: [] }),
    getSetting: (id) => (asked.push(`setting ${id}`), unset()),
    putSetting: unset,
    resetSetting: unset,
    listFiles: async () => [],
    readFile: async () => new Uint8Array(),
    sendFile: async () => {},
    removeFile: async () => {},
    saveFiles: async () => ({ saved: false }) as never,
    callQuery: async (method) => (asked.push(`query ${method}`), { ok: true, reply: new Uint8Array() }),
    subscribe: () => () => {},
  };
  return { channel, asked };
}

afterEach(() => {
  vi.useRealTimers();
  document.body.innerHTML = '';
});

describe('every module page', () => {
  it('is found', () => expect(Object.keys(pages).length).toBeGreaterThan(0));

  it.each(Object.entries(pages))('%s asks again while it is open and nothing once closed', async (_path, page) => {
    if (!isModulePage(page)) throw new Error('Not a module page.');
    vi.useFakeTimers();
    const { channel, asked } = quietDevice();
    const host = document.body.appendChild(document.createElement('div'));
    const dispose = render(() => createComponent(page.Page, { client: createModuleClient(channel) }), host);
    await vi.advanceTimersByTimeAsync(3000);
    const before = asked.length;
    await vi.advanceTimersByTimeAsync(2000);
    expect(asked.length, 'the page reads through useQuery or client.live').toBeGreaterThan(before);
    dispose();
    await vi.advanceTimersByTimeAsync(100);
    const closed = asked.length;
    await vi.advanceTimersByTimeAsync(3000);
    expect(asked).toHaveLength(closed);
  });
});
