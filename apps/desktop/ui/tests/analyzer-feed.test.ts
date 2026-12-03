// The shared analyzer feed (apps/desktop/ui/src/analyzer/analyzer-feed.ts): one stream and one worker for the Scope and the Spectrum, started
// only while a pane shows one of them.
import { createRoot, createSignal } from 'solid-js';
import { afterEach, expect, test, vi } from 'vitest';
import type { AnalyzerHost } from '@digi/workbench-core/host/host.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { WorkerFactory, WorkerPort } from '@digi/workbench-core/workers.ts';
import { createAnalyzerFeed } from '../src/analyzer/analyzer-feed.ts';

afterEach(() => vi.useRealTimers());

function setup(initial: { active: boolean; target?: Target }) {
  vi.useFakeTimers();
  const host = {
    open: vi.fn().mockResolvedValue(7),
    read: vi.fn().mockResolvedValue({ generation: 1, rate: 48000, left: [0, 0], right: [0, 0] }),
    close: vi.fn().mockResolvedValue(undefined),
  } satisfies AnalyzerHost;
  const made: (WorkerPort & { terminated: boolean })[] = [];
  const workers: WorkerFactory<'analyzer'> = {
    create() {
      const worker = {
        terminated: false,
        onmessage: null,
        onerror: null,
        postMessage: vi.fn(),
        terminate() {
          worker.terminated = true;
        },
      } as unknown as WorkerPort & { terminated: boolean };
      made.push(worker);
      return worker;
    },
  };
  const [active, setActive] = createSignal(initial.active);
  const [target, setTarget] = createSignal<Target>(initial.target ?? { kind: 'emulator' });
  const dispose = createRoot((dispose) => {
    createAnalyzerFeed({ host, workers, target, active });
    return dispose;
  });
  return { host, made, setActive, setTarget, dispose };
}

test('nothing is opened while no pane shows Scope or Spectrum', async () => {
  const { host, made, dispose } = setup({ active: false });
  await vi.advanceTimersByTimeAsync(200);
  expect(host.open).not.toHaveBeenCalled();
  expect(made).toHaveLength(0);
  dispose();
});

test('showing the views opens one stream and one worker; hiding them closes both', async () => {
  const { host, made, setActive, dispose } = setup({ active: false });
  setActive(true);
  await vi.advanceTimersByTimeAsync(200);
  expect(host.open.mock.calls).toEqual([['emulator']]);
  expect(made).toHaveLength(1);
  // the Scope and the Spectrum showing together change nothing: the feed is one, `active` is one value
  setActive(true);
  await vi.advanceTimersByTimeAsync(200);
  expect(host.open).toHaveBeenCalledOnce();
  setActive(false);
  await vi.advanceTimersByTimeAsync(200);
  expect(host.close).toHaveBeenCalledWith(7);
  expect(made[0]!.terminated).toBe(true);
  dispose();
});

test('a USB target reads the remote source, and a target change reopens it', async () => {
  const { host, setTarget, dispose } = setup({ active: true });
  await vi.advanceTimersByTimeAsync(100);
  setTarget({ kind: 'midi', port: 'Elektron Digitone II' } as Target);
  await vi.advanceTimersByTimeAsync(200);
  expect(host.open.mock.calls.map(([source]) => source)).toEqual(['emulator', 'remote']);
  dispose();
});
