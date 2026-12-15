import { beforeEach, expect, it, vi } from 'vitest';
import { createTauriHost } from '../src/host/tauri-host';

const { invoke, listen } = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke, isTauri: () => true }));
vi.mock('@tauri-apps/api/event', () => ({ listen }));

beforeEach(() => {
  invoke.mockReset().mockResolvedValue(undefined);
  listen.mockReset();
});

async function request(decide: () => Promise<boolean>) {
  await createTauriHost().workspaces!.onQuitRequested!(decide);
  const handler = listen.mock.calls[0]![1] as () => Promise<void>;
  await handler();
  return invoke.mock.calls.map((call) => call[0]);
}

it('a failing decision takes the quit fallback, not Cancel', async () => {
  const commands = await request(() => Promise.reject(new Error('decision failed')));
  expect(commands).toContain('workspace_quit_fallback');
  expect(commands).not.toContain('workspace_quit_cancel');
  expect(commands).not.toContain('workspace_quit');
});

it('a decision that answers goes to workspace_quit', async () => {
  const commands = await request(async () => true);
  expect(commands).toContain('workspace_quit');
  expect(commands).not.toContain('workspace_quit_fallback');
});

it('a repeated request with a failed acknowledgement while the dialog is open does not take the fallback', async () => {
  let answer!: (quit: boolean) => void;
  await createTauriHost().workspaces!.onQuitRequested!(() => new Promise<boolean>((resolve) => (answer = resolve)));
  const handler = listen.mock.calls[0]![1] as () => Promise<void>;
  const first = handler();
  await vi.waitFor(() => expect(answer).toBeTypeOf('function'));
  invoke.mockImplementation((command: string) =>
    command === 'workspace_quit_ack' ? Promise.reject(new Error('ack failed')) : Promise.resolve(undefined),
  );
  await handler();
  expect(invoke.mock.calls.map((call) => call[0])).not.toContain('workspace_quit_fallback');
  answer(true);
  await first;
});
