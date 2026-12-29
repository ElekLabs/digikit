// The quit's last step (src/workspace/workspace-quit.ts): what would go on without the app is ended before the host is told it may quit.
import type { QuitDecision } from '@digi/workbench-core/host/workspace.ts';
import { createRoot } from 'solid-js';
import { expect, test, vi } from 'vitest';
import { bindQuit } from '../src/workspace/workspace-quit';

test.each([
  ['quit', ['decide', 'leaving']],
  ['keep', ['decide', 'leaving']],
  ['stay', ['decide']],
] as const)('a decision to %s', async (decision: QuitDecision, steps) => {
  const did: string[] = [];
  let request: (() => Promise<QuitDecision>) | undefined;
  const dispose = createRoot((stop) => {
    bindQuit({
      host: { onQuitRequested: async (decide) => ((request = decide), () => {}) },
      decide: async () => (did.push('decide'), decision),
      leaving: async () => void did.push('leaving'),
      report: () => {},
    });
    return stop;
  });
  await vi.waitFor(() => expect(request).toBeDefined());
  await expect(request!()).resolves.toBe(decision);
  expect(did).toEqual(steps);
  dispose();
});
