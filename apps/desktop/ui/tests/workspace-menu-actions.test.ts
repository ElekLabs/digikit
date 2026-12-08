import { createRoot, createSignal } from 'solid-js';
import { expect, onTestFinished, test, vi } from 'vitest';
import { bindWorkspaceMenu } from '../src/emulator/workspace-menu-actions';

const allowed = { visible: true, enabled: true };

test('each native item follows the planner: its states are sent per command and follow a change of the facts', async () => {
  const setActionStates = vi.fn(async (_states: Record<string, boolean>) => {});
  const [refused, setRefused] = createSignal(true);
  const dispose = createRoot((dispose) => {
    bindWorkspaceMenu({
      host: { setActionStates },
      session: { submit: vi.fn(async () => ({ kind: 'done' as const })) },
      explain: (command) =>
        command.kind === 'save' && refused()
          ? { visible: true, enabled: false, reason: 'Wait for Starting emulator to finish' }
          : allowed,
      announce: vi.fn(),
      rename: vi.fn(),
      report: vi.fn(),
    });
    return dispose;
  });
  onTestFinished(dispose);
  await Promise.resolve();

  expect(setActionStates).toHaveBeenLastCalledWith({
    new: true,
    open: true,
    save: false,
    'save-as': true,
    rename: true,
    close: true,
  });
  setRefused(false);
  expect(setActionStates).toHaveBeenLastCalledWith({
    new: true,
    open: true,
    save: true,
    'save-as': true,
    rename: true,
    close: true,
  });
});

test('a late native event for a refused command says why and runs nothing; one for an enabled command runs and a stopped binding ignores both', async () => {
  const submit = vi.fn(async () => ({ kind: 'done' as const }));
  const announce = vi.fn();
  const disposeListener = vi.fn();
  let receive: ((action: string) => void) | undefined;
  const [refused, setRefused] = createSignal(true);
  const dispose = createRoot((dispose) => {
    bindWorkspaceMenu({
      host: {
        setActionStates: async () => {},
        onAction: async (handler) => {
          receive = handler;
          return disposeListener;
        },
      },
      session: { submit },
      explain: () =>
        refused() ? { visible: true, enabled: false, reason: 'Wait for Saving workspace to finish' } : allowed,
      announce,
      rename: vi.fn(),
      report: vi.fn(),
    });
    return dispose;
  });
  onTestFinished(dispose);
  await Promise.resolve();

  receive?.('open');
  expect(submit).not.toHaveBeenCalled();
  expect(announce).toHaveBeenCalledWith('Wait for Saving workspace to finish');
  setRefused(false);
  receive?.('open');
  expect(submit).toHaveBeenCalledOnce();
  dispose();
  expect(disposeListener).toHaveBeenCalledOnce();
  receive?.('open');
  expect(submit).toHaveBeenCalledOnce();
});

test('each native action submits the command of its id, and Rename opens the menu popover instead', async () => {
  const submit = vi.fn(async (_command: { kind: string }) => ({ kind: 'done' as const }));
  const rename = vi.fn();
  let receive: ((action: string) => void) | undefined;
  const dispose = createRoot((dispose) => {
    bindWorkspaceMenu({
      host: {
        setActionStates: async () => {},
        onAction: async (handler) => {
          receive = handler;
          return () => {};
        },
      },
      session: { submit },
      explain: () => allowed,
      announce: vi.fn(),
      rename,
      report: vi.fn(),
    });
    return dispose;
  });
  onTestFinished(dispose);
  await Promise.resolve();

  for (const id of ['new', 'open', 'save', 'save-as', 'close']) receive?.(id);
  expect(submit.mock.calls.map(([command]) => command.kind)).toEqual(['new', 'open', 'save', 'saveAs', 'close']);
  receive?.('rename');
  expect(rename).toHaveBeenCalledOnce();
  expect(submit).toHaveBeenCalledTimes(5);
});
