// @vitest-environment happy-dom
// The contract of live module pages, over every module that ships a page (found by its folder, so a new one is covered without a list). The device
// is the page's own preview (`workbench/preview.ts`), its answers held still: the page keeps asking for what it shows, a changed answer of any
// read it asks again shows in the page, with no code of the module for it, and a closed page asks nothing.
import type { DescService } from '@bufbuild/protobuf';
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  createMemoryModuleChannel,
  createModuleClient,
  isModulePage,
  type MemoryQueryService,
  type ModuleChannel,
  type SettingsSchema,
} from '@digi/module-ui';
import { changedReply } from '@digi/module-ui/testing';

const pages = import.meta.glob(
  ['../../../../../modules/*/*/*/workbench/index.tsx', '../../../../../tests/fixtures/modules/*/workbench/index.tsx'],
  { eager: true, import: 'default' },
);
const previews = import.meta.glob<{
  schema?: SettingsSchema;
  default: (loaded: () => undefined) => MemoryQueryService;
}>(
  ['../../../../../modules/*/*/*/workbench/preview.ts', '../../../../../tests/fixtures/modules/*/workbench/preview.ts'],
  { eager: true },
);
const generated = import.meta.glob<Record<string, unknown>>(
  [
    '../../../../../modules/*/*/*/workbench/gen/*_pb.js',
    '../../../../../tests/fixtures/modules/*/workbench/gen/*_pb.js',
    '../../../../../tests/fixtures/modules/*/workbench/gen/settings.ts',
  ],
  { eager: true },
);

/** The preview as a device that stays still until told: each request answers as it did the first time. */
function stillDevice(folder: string) {
  const preview = previews[`${folder}/preview.ts`];
  if (!preview) throw new Error(`${folder} has no preview.ts: a page ships one, the contract runs against it.`);
  const files = Object.entries(generated).filter(([path]) => path.startsWith(`${folder}/gen/`));
  const exported = files.flatMap(([, file]) => Object.values(file) as { kind?: string }[]);
  const desc = exported.find((value) => value?.kind === 'service') as DescService | undefined;
  const schema =
    preview.schema ?? (files.find(([path]) => path.endsWith('/settings.ts'))?.[1].schema as SettingsSchema);
  const { channel } = createMemoryModuleChannel(schema, { service: preview.default(() => undefined) });
  const asked: string[] = [];
  const replies = new Map<string, Uint8Array>();
  let changed: { read: string | undefined } | undefined;

  const callQuery: ModuleChannel['callQuery'] = async (number, request) => {
    const method = desc!.methods[number - 1]!;
    const read = `query ${method.name}`;
    asked.push(read);
    const key = `${number} ${request.join()}`;
    let reply = replies.get(key);
    if (!reply) {
      const result = await channel.callQuery(number, request);
      if (!result.ok) return result;
      replies.set(key, (reply = result.reply));
    }
    if (changed) {
      reply = changedReply(method.output, reply, changed.read !== read);
    }
    return { ok: true, reply };
  };
  const getSetting: ModuleChannel['getSetting'] = async (id) => {
    const read = `setting ${id}`;
    asked.push(read);
    const result = await channel.getSetting(id);
    if (!result.ok || changed?.read !== read) return result;
    return { ok: true, value: new TextEncoder().encode('~'), revision: result.revision + 1 };
  };

  return {
    channel: { ...channel, callQuery, getSetting },
    asked,
    /** From now on every revision has moved, and `read` answers with other values. */
    changeOnDevice: (read: string | undefined) => void (changed = { read }),
  };
}

/** What the user sees. */
const shown = (host: HTMLElement) =>
  host.innerHTML +
  [...host.querySelectorAll<HTMLInputElement>('input, select')].map((c) => `${c.value}:${c.checked}`).join();

async function open(path: string) {
  const page = pages[path];
  if (!isModulePage(page)) throw new Error('Not a module page.');
  const device = stillDevice(path.slice(0, path.lastIndexOf('/')));
  const host = document.body.appendChild(document.createElement('div'));
  const dispose = render(() => createComponent(page.Page, { client: createModuleClient(device.channel) }), host);
  await vi.advanceTimersByTimeAsync(3000);
  const close = () => {
    dispose();
    host.remove();
  };
  return { ...device, host, close };
}

/** The page after every revision moved and `read` (if any) changed, and whether `of` was asked again. */
async function after(path: string, read: string | undefined, of: string) {
  const view = await open(path);
  const before = view.asked.length;
  view.changeOnDevice(read);
  await vi.advanceTimersByTimeAsync(6000);
  const result = { shown: shown(view.host), askedAgain: view.asked.slice(before).includes(of) };
  view.close();
  return result;
}

afterEach(() => {
  vi.useRealTimers();
  document.body.innerHTML = '';
});

describe('every module page', () => {
  it('is found', () => expect(Object.keys(pages).length).toBeGreaterThan(0));

  it.each(Object.keys(pages))('%s asks again while it is open and nothing once closed', async (path) => {
    vi.useFakeTimers();
    const view = await open(path);
    const before = view.asked.length;
    await vi.advanceTimersByTimeAsync(2000);
    expect(view.asked.length, 'the page reads through useQuery or client.live').toBeGreaterThan(before);
    view.close();
    await vi.advanceTimersByTimeAsync(100);
    const closed = view.asked.length;
    await vi.advanceTimersByTimeAsync(3000);
    expect(view.asked).toHaveLength(closed);
  });

  it.each(Object.keys(pages))('%s shows a changed answer of every read it asks again', async (path) => {
    vi.useFakeTimers();
    const view = await open(path);
    const reads = [...new Set(view.asked)];
    view.close();
    let checked = 0;
    for (const read of reads) {
      const changed = await after(path, read, read);
      // a read made once, at open: what belongs to the loaded module instance
      if (!changed.askedAgain) continue;
      checked++;
      const control = await after(path, undefined, read);
      expect(changed.shown === control.shown, `the page does not show a change of ${read}`).toBe(false);
    }
    expect(checked, 'some read is asked again').toBeGreaterThan(0);
  });
});
