// @vitest-environment happy-dom

import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, expect, test, vi } from 'vitest';
import AppProvider from '@digi/workbench-core/ui/transfer/AppProvider.tsx';
import { createFakeTransferApp } from '@digi/workbench-core/transfer/fake-app.ts';
import type { TargetBinding } from '@digi/workbench-core/transfer/target.ts';
import RemoteAudio from '../src/remote/RemoteAudio';
import type { MonitorState, RemoteAudioController } from '../src/remote/audio';

// happy-dom has no Popover API: a popover is open from showPopover to hidePopover
const openPopovers = new WeakSet<Element>();
HTMLElement.prototype.showPopover = function () {
  openPopovers.add(this);
};
HTMLElement.prototype.hidePopover = function () {
  openPopovers.delete(this);
};
const matches = HTMLElement.prototype.matches;
HTMLElement.prototype.matches = function (selector: string) {
  return selector === ':popover-open' ? openPopovers.has(this) : matches.call(this, selector);
};

afterEach(() => document.body.replaceChildren());

function mount(initial: MonitorState) {
  const [state] = createSignal(initial);
  const audio = {
    state,
    select: vi.fn(async () => {}),
    release: vi.fn(async () => {}),
    choose: vi.fn(async () => {}),
    refresh: vi.fn(async () => {}),
    check: vi.fn(async () => {}),
  };
  const source = {
    target: { kind: 'midi', port: 'Elektron Device' },
    beforeLeave: () => () => {},
  } as unknown as TargetBinding;
  const root = document.createElement('div');
  document.body.append(root);
  render(
    () => (
      <AppProvider app={createFakeTransferApp()}>
        <RemoteAudio audio={audio as unknown as RemoteAudioController} source={() => source} />
      </AppProvider>
    ),
    root,
  );
  return { root, audio };
}

test('the status bar item names the choice and its menu checks it; choosing an input calls the owner', () => {
  const { root, audio } = mount({ inputs: [{ id: 'usb', name: 'USB stereo' }], choice: 'auto' });
  const button = root.querySelector('button.remote-audio') as HTMLButtonElement;
  expect(button.textContent).toContain('USB audio: Auto');
  button.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
  const rows = [...root.querySelectorAll<HTMLElement>('.menu-row')];
  const named = (label: string) => rows.find((row) => row.textContent?.includes(label))!;
  expect(named('Auto').getAttribute('aria-checked')).toBe('true');
  expect(named('USB stereo').getAttribute('aria-checked')).toBe('false');
  expect(root.textContent).toContain('Choose an input if needed');
  named('USB stereo').click();
  expect(audio.choose).toHaveBeenCalledWith('usb');
});
