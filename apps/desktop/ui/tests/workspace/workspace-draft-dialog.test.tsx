// @vitest-environment happy-dom

import { expect, test, vi } from 'vitest';
import { render } from 'solid-js/web';
import { createSignal } from 'solid-js';
import WorkspaceDraftDialog from '../../src/workspace/WorkspaceDraftDialog';
import type { WorkspaceSession } from '../../src/session/session';

vi.mock('@digi/workbench-core/ui/transfer/port-list.ts', async () => {
  const { createSignal } = await import('solid-js');
  return { createPortList: () => ({ ports: createSignal<string[]>([])[0], rescanButton: async () => {} }) };
});

// The dialog owns the name of the new workspace: the open workspace's name is only read by its own rename, never here.
function dialog() {
  const [name, setName] = createSignal('Open One');
  const answerDraft = vi.fn();
  const fake = {
    draft: () => false,
    busy: () => false,
    explain: () => ({ visible: true, enabled: true }),
    act: (_command: unknown, act: () => unknown) => void act(),
    job: () => undefined,
    error: () => undefined,
    name,
    setName,
    firmwarePath: () => '/f.syx',
    draftError: () => undefined,
    chooseFirmware: async () => undefined,
    dismissDraft: vi.fn(),
    answerDraft,
  } as unknown as WorkspaceSession;
  const root = document.createElement('div');
  document.body.append(root);
  render(() => <WorkspaceDraftDialog workspace={fake} />, root);
  const input = root.querySelector<HTMLInputElement>('label input:not([type=radio])')!;
  const button = (text: string) => [...root.querySelectorAll('button')].find((b) => b.textContent?.trim() === text)!;
  return { name, input, button, answerDraft, fake };
}

test('typing a name and cancelling leaves the open workspace name unchanged', () => {
  const { name, input, button, fake } = dialog();
  expect(input.value).toBe('Untitled Workspace');
  input.value = 'Typed';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  button('Cancel').click();
  expect(name()).toBe('Open One');
  expect(fake.dismissDraft).toHaveBeenCalled();
});

test('Create uses the typed name', async () => {
  const { input, button, answerDraft } = dialog();
  input.value = 'Typed';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  button('Create…').click();
  await vi.waitFor(() =>
    expect(answerDraft).toHaveBeenCalledWith({ kind: 'emulator', firmware: '/f.syx', saveTo: 'folder', name: 'Typed' }),
  );
});
