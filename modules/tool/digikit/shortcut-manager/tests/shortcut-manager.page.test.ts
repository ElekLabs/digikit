// @vitest-environment happy-dom
// The Workbench page over the memory channel, answered by the preview's sample instrument.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  createMemoryModuleChannel,
  createModuleClient,
  memoryQueryService,
  type ModuleChannel,
  type ServiceHandlers,
} from '@digi/module-ui';
import page from '../workbench/index';
import { Refusal, Shortcuts } from '../workbench/gen/shortcuts_pb.js';
import { schema } from '../workbench/preview';
import { instruments, key } from '../workbench/preview-data';
import { SampleDevice } from '../workbench/preview-device';

const disposers: (() => void)[] = [];
afterEach(() => {
  for (const dispose of disposers.splice(0)) dispose();
  document.body.innerHTML = '';
});

function open(
  device: SampleDevice,
  options: { handlers?: Partial<ServiceHandlers<typeof Shortcuts>>; silent?: () => boolean } = {},
) {
  const handlers = { ...device.handlers, ...options.handlers };
  const { channel } = createMemoryModuleChannel(schema, { service: memoryQueryService(Shortcuts, handlers) });
  const callQuery: ModuleChannel['callQuery'] = async (number, request) =>
    options.silent?.() ? { ok: false, error: { kind: 'timeout' } } : channel.callQuery(number, request);
  const host = document.createElement('div');
  document.body.append(host);
  disposers.push(
    render(() => createComponent(page.Page, { client: createModuleClient({ ...channel, callQuery }) }), host),
  );
  return host;
}

const sample = () => new SampleDevice(instruments.dn2);

/** The row of the action with this label. */
const row = (host: HTMLElement, label: string) =>
  [...host.querySelectorAll<HTMLElement>('.sm-action')].find((li) => li.textContent.includes(label));
const button = (root: HTMLElement | undefined, name: string) =>
  [...(root?.querySelectorAll('button') ?? [])].find((b) => b.textContent === name);
const form = (host: HTMLElement) => host.querySelector('form');
const submit = (host: HTMLElement) => form(host)?.querySelector<HTMLButtonElement>('button[type=submit]');

async function edit(host: HTMLElement, label: string) {
  await vi.waitFor(() => expect(row(host, label)).toBeDefined());
  button(row(host, label), 'Edit')!.click();
}

/** Picks a key in the Hold or the Press list of the open form. */
function pick(host: HTMLElement, list: 'Hold' | 'Press', name: string) {
  const select = [...form(host)!.querySelectorAll('label')]
    .find((label) => label.firstElementChild?.textContent === list)!
    .querySelector('select')!;
  select.value = [...select.options].find((option) => option.textContent === name)!.value;
  select.dispatchEvent(new Event('change', { bubbles: true }));
}

async function save(host: HTMLElement) {
  await vi.waitFor(() => expect(submit(host)?.disabled).toBe(false));
  submit(host)!.click();
}

describe('the list', () => {
  it('joins the pages of the device and groups the actions by module', async () => {
    const actions = Array.from({ length: 9 }, (_, i) => ({
      moduleName: i < 5 ? 'First Module' : 'a/second',
      label: `Action ${i}`,
      keys: { hold: key('FUNC'), first: key(`TRIG${i + 1}`), count: 1 },
    }));
    const host = open(new SampleDevice(instruments.dn2, actions));
    await vi.waitFor(() => expect(host.querySelectorAll('.sm-action')).toHaveLength(9));
    expect([...host.querySelectorAll('h2')].map((h) => h.textContent)).toEqual(['First Module', 'a/second']);
    expect(row(host, 'Action 8')?.querySelector('kbd')?.textContent).toBe('FUNC + TRIG 9');
  });

  it('reads again when the list changed between two pages', async () => {
    const device = sample();
    let calls = 0;
    const host = open(device, {
      handlers: {
        list: async (request) => {
          const reply = await device.handlers.list(request);
          // the first page of the first read carries an old revision
          return { ...reply, revision: calls++ === 0 ? 99 : 1, next: request.first ? 0 : 3 };
        },
      },
    });
    await vi.waitFor(() => expect(row(host, 'Mantra page')).toBeDefined());
    expect(calls).toBeGreaterThanOrEqual(4);
  });
});

describe('a change', () => {
  it('saves a key group for this project, says to save the project, and resets', async () => {
    const device = sample();
    const host = open(device);
    await edit(host, 'Solo a track');
    // the action takes a key group, so the list offers only groups
    const offered = [...form(host)!.querySelectorAll('select')[1]!.options].map((o) => o.textContent);
    expect(offered).toEqual(['TRIG 1-16']);
    pick(host, 'Hold', 'PTN');
    await vi.waitFor(() => expect(form(host)?.querySelector('input[type=radio]')).not.toBeNull());
    form(host)!.querySelectorAll<HTMLInputElement>('input[type=radio]')[1]!.click();
    await save(host);
    await vi.waitFor(() => expect(row(host, 'Solo a track')?.textContent).toContain('Save the project to keep it.'));
    expect(form(host)).toBeNull();
    await vi.waitFor(() => expect(row(host, 'Solo a track')?.querySelector('kbd')?.textContent).toBe('PTN + TRIG 1-16'));

    button(row(host, 'Solo a track'), 'Reset')!.click();
    await vi.waitFor(() => expect(row(host, 'Solo a track')?.querySelector('kbd')?.textContent).toBe('TRK + TRIG 1-16'));
    expect(button(row(host, 'Solo a track'), 'Reset')).toBeUndefined();
  });

  it('offers no change for an action whose key group the instrument lacks', async () => {
    const device = sample();
    const host = open(device, {
      handlers: {
        list: async (request) => {
          const reply = await device.handlers.list(request);
          return { ...reply, actions: reply.actions?.map((a) => (a.group ? { ...a, noGroup: true } : a)) };
        },
      },
    });
    await vi.waitFor(() => expect(row(host, 'Solo a track')?.textContent).toContain('does not have the keys'));
    expect(button(row(host, 'Solo a track'), 'Edit')).toBeUndefined();
    expect(button(row(host, 'Mantra page'), 'Edit')).toBeDefined();
  });

  it('asks for no store when no project can take it, and saves for every project', async () => {
    const device = sample();
    device.project = false;
    const host = open(device);
    await edit(host, 'Mantra page');
    pick(host, 'Press', 'YES');
    await save(host);
    await vi.waitFor(() => expect(form(host)).toBeNull());
    expect(device.keysOf('Mantra page')?.first).toBe(key('YES'));
  });

  it('names what the instrument does with the keys before it uses them anyway', async () => {
    const host = open(sample());
    await edit(host, 'Track manager');
    await vi.waitFor(() => expect(submit(host)?.textContent).toBe('Save'));
    pick(host, 'Hold', 'FUNC');
    pick(host, 'Press', 'STOP');
    await vi.waitFor(() => expect(form(host)?.textContent).toContain('PASTE PATTERN'));
    expect(submit(host)?.textContent).toBe('Use anyway');
  });

  it('keeps the form open and says why when the device does not save', async () => {
    const device = sample();
    device.refuse = Refusal.SHORTCUTS_FULL;
    const host = open(device);
    await edit(host, 'Mantra page');
    pick(host, 'Press', 'YES');
    await save(host);
    await vi.waitFor(() => expect(form(host)?.textContent).toContain('Not saved: shortcuts full'));
  });
});

describe('the device', () => {
  it('closes the form of a module that unloads and says that nothing was saved', async () => {
    const device = sample();
    const host = open(device);
    await edit(host, 'Mantra page');
    device.unload('Mantra');
    await vi.waitFor(() => expect(host.textContent).toContain('Mantra page is not loaded now.'), { timeout: 3000 });
    expect(form(host)).toBeNull();
    expect(row(host, 'Mantra page')).toBeUndefined();
  });

  it('keeps the list and takes no change while it does not answer', async () => {
    let silent = false;
    const host = open(sample(), { silent: () => silent });
    await vi.waitFor(() => expect(row(host, 'Mantra page')).toBeDefined());
    silent = true;
    await vi.waitFor(() => expect(host.textContent).toContain('stopped answering'), { timeout: 3000 });
    expect(button(row(host, 'Mantra page'), 'Edit')?.disabled).toBe(true);
  });
});
