// The emulator the native side already runs: a boot an earlier page started and left (a restart of the page leaves the controller running), or an
// emulator the launcher loaded. `observe` reads what the native side holds, `settle` waits for its boot to end, `adopt` makes the running emulator the
// workspace's. A card the workspace mounted is taken over with the work a boot of our own does after it (`takeOver`: setup, the booted event), decided by
// the same rules; the launcher's emulator has no card and nothing to add. The target owns the state; this file owns the concept.
import { createSignal } from 'solid-js';
import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import { isFirmwareBoot } from '@digi/workbench-core/jobs/jobs-core.ts';
import type { ControllerStatus } from '@digi/workbench-core/runtime/runtime.ts';
import type { LoadResult, LoadSpec } from '../../emulator/firmware';
import { StartRefused } from '../../workspace/workspace-failure';
import type { StepResult } from '../executor';
import type { NativeFacts, TargetRun } from './target';

/** What the target asks of the native side, which a restart of the page leaves running. */
export interface NativeDeps {
  /** The controller's status: its job, and the card of what it runs. */
  status(): Promise<ControllerStatus | undefined>;
  /** Cancel the controller's job: the boot another page started. */
  cancel(): Promise<void>;
  /** Take over the session the controller holds. */
  join(): Promise<void>;
  /** Resolves a moment later, or at once when `signal` aborts: the pace of the wait for a boot. */
  next(signal: AbortSignal): Promise<void>;
}

export interface TakeoverDeps {
  native: NativeDeps;
  host: Pick<WorkspaceHost, 'cardOwner'>;
  /** What the workspace's card loads, as the document says now (the spec its own boot would have had). */
  cardSpec(card: string): Promise<LoadSpec>;
  /** What follows a boot, run for the card that booted. */
  takeOver(spec: LoadSpec, why: string, run: { job: NonNullable<TargetRun['job']>; signal: AbortSignal }): Promise<LoadResult>;
  /** The target holds `card` as its running card. */
  hold(card: string): Promise<void>;
  /** A cold boot of the card finished (not a resume of its checkpoint): an event for the session. */
  booted(): void;
  /** The target holds the emulator the launcher loaded: no card. */
  holdLauncher(): void;
}

export function createTakeover(deps: TakeoverDeps) {
  const { native } = deps;
  /** What the native side held when it was last read (`observe`). */
  const [facts, setFacts] = createSignal<NativeFacts>({ booting: false });

  async function observe() {
    const status = await native.status().catch(() => undefined);
    const booting = isFirmwareBoot(status?.job);
    const path = (booting ? status?.job?.card : status?.firmware?.card) ?? undefined;
    const owner = path ? await deps.host.cardOwner(path).catch(() => null) : null;
    setFacts({ booting, ...(path && owner && { card: { path, ...owner } }) });
  }

  /** Wait for the boot the native side runs to end. A stop of `signal` cancels that boot. A boot that failed leaves nothing to take over. */
  async function settle(signal: AbortSignal) {
    const stop = () => void native.cancel().catch(() => {});
    signal.addEventListener('abort', stop, { once: true });
    try {
      for (;;) {
        await observe();
        if (!facts().booting || signal.aborted) return;
        await native.next(signal);
      }
    } finally {
      signal.removeEventListener('abort', stop);
    }
  }

  /** The emulator the native side runs is the workspace's now: the card it mounted gets the work after its boot, else the launcher's file is kept. */
  async function adopt(signal: AbortSignal, run: TargetRun): Promise<StepResult> {
    await native.join();
    const card = facts().card?.path;
    if (!card) return void deps.holdLauncher();
    const spec = await deps.cardSpec(card);
    await deps.hold(card);
    const result = await deps.takeOver(spec, 'Took over the boot of', { job: run.job!, signal });
    if (result.kind === 'cancelled') return { kind: 'cancelled' };
    if (result.kind === 'refused') throw new StartRefused(result.reason);
    if (result.outcome.kind !== 'resumed') deps.booted();
  }

  return { facts, observe, settle, adopt };
}
