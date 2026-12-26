// @vitest-environment happy-dom
// The screens of a module's settings show a value another writer changed, with no action of the user.
import { createComponent, type Component } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  createMemoryModuleChannel,
  createModuleClient,
  LiveContext,
  type DynamicSettings,
  type SettingsSchema,
} from '@digi/module-ui';
import FileChoice from '@digi/workbench-core/ui/module-ui/FileChoice.tsx';
import SettingField from '@digi/workbench-core/ui/module-ui/SettingField.tsx';
import type { PageCtx } from '@digi/workbench-core/ui/transfer/TransferParts.tsx';

const schema = {
  module: 'test/form',
  name: 'Form',
  version: 1,
  settings: [
    { id: 'name', label: 'Name', kind: 'text', apply: 'immediate', maxBytes: 16 },
    {
      id: 'kit',
      label: 'Kit',
      kind: 'file-name',
      apply: 'immediate',
      maxBytes: 16,
      extension: 'kit',
      resetLabel: 'None',
    },
  ],
} as const satisfies SettingsSchema;

/** A page's client and another writer of the same store. */
function device() {
  const { channel } = createMemoryModuleChannel(schema);
  const client = createModuleClient(channel);
  const writer = createModuleClient(channel).settings(schema);
  return { client, writer, settings: client.settings(schema) as unknown as DynamicSettings };
}

let dispose: (() => void) | undefined;
/** Renders `component` inside the page's live reads. */
function show<P extends Record<string, unknown>>(page: ReturnType<typeof device>, component: Component<P>, props: P) {
  const host = document.body.appendChild(document.createElement('div'));
  dispose = render(
    () =>
      createComponent(LiveContext.Provider, {
        value: page.client.live,
        get children() {
          return createComponent(component, props);
        },
      }),
    host,
  );
  return host;
}

afterEach(() => {
  dispose?.();
  vi.useRealTimers();
  document.body.innerHTML = '';
});

describe('a settings screen', () => {
  it('shows a text another writer stored', async () => {
    vi.useFakeTimers();
    const page = device();
    const host = show(page, SettingField, { field: schema.settings[0], settings: page.settings });
    await vi.advanceTimersByTimeAsync(300);
    const input = () => host.querySelector('input')!;
    expect(input().value).toBe('');
    await page.writer.get('name');
    await page.writer.put('name', 'Lead');
    await vi.advanceTimersByTimeAsync(300);
    expect(input().value).toBe('Lead');
  });

  it('shows the file another writer chose', async () => {
    vi.useFakeTimers();
    const page = device();
    const ctx = { busy: () => undefined, run: async () => {} } as unknown as PageCtx;
    const files = () => [
      { name: 'a.kit', size: 1 },
      { name: 'b.kit', size: 1 },
    ];
    const host = show(page, FileChoice, {
      ctx,
      id: 'test/form',
      field: schema.settings[1],
      settings: page.settings,
      files,
    });
    await vi.advanceTimersByTimeAsync(300);
    const select = () => host.querySelector('select')!;
    expect(select().value).toBe('');
    await page.writer.get('kit');
    await page.writer.put('kit', 'b.kit');
    await vi.advanceTimersByTimeAsync(300);
    expect(select().value).toBe('b.kit');
  });
});
