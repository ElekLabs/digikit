// What the emulator is doing, and the one owner of it: stopped, a boot under way, running (with how the setup after its boot ended), or being
// stopped. Everything that asks "is the emulator loaded" (the planner's facts, the target's stop, the controls) reads it through `loaded`; the
// status the running image reports (the device, the version) is part of the running value, so one verb changes both. The firmware changes it only
// through these verbs.
import { createSignal } from 'solid-js';
import type { RuntimeSnapshot } from '@digi/workbench-core/runtime/runtime.ts';

/**
 * How the setup after a boot ended: nothing to do or done (`done`), the defaults went on the card (`installed`), or a part of it failed
 * (`failed`: `what` could not be installed, `reason` says why). A failed setup leaves the emulator running core-only: it is a degraded start,
 * not a start that did not happen.
 */
export type SetupResult = 'done' | 'installed' | { kind: 'failed'; what: string; reason: string; fix?: string };

/** What the running image reports (the device, the version, the instruction count). */
export type ImageStatus = RuntimeSnapshot['status'];

/** The emulator runs an image: what it reports, and how the setup after its boot ended. */
export interface Running {
  kind: 'running';
  status: ImageStatus;
  setup: SetupResult | undefined;
}

export type RunState =
  | { kind: 'stopped' }
  /** A load is under way, or the controller's report is being read (`reconciling`): the emulator claims nothing until that ends. */
  | { kind: 'booting' }
  | Running
  | { kind: 'stopping' };

export function createRunState() {
  const [state, setState] = createSignal<RunState>({ kind: 'stopped' });
  const running = (): Running | undefined => {
    const s = state();
    return s.kind === 'running' ? s : undefined;
  };

  return {
    state,
    /** The emulator runs an image. */
    loaded: () => state().kind === 'running',
    /** What the running image reports; none while nothing runs. */
    status: (): ImageStatus | undefined => running()?.status,
    /** How the setup of the running emulator ended; none while it has not ended, or nothing runs. */
    setup: (): SetupResult | undefined => running()?.setup,
    /** A load begins: nothing is claimed until the controller reports an image. */
    booting: () => setState({ kind: 'booting' }),
    /**
     * An operation ended without a clean result (a load refused or cancelled, a stop that threw), so the owner does not know what runs: it claims
     * nothing while the caller reads the controller's report, which ends in `running` (the report's image) or `stopped`.
     */
    reconciling: () => setState({ kind: 'booting' }),
    /** The emulator reports `status`: it runs. A report of the image that runs already keeps what the setup came to. */
    running(status: ImageStatus) {
      const s = state();
      if (s.kind === 'stopping') return;
      setState({ kind: 'running', status, setup: s.kind === 'running' ? s.setup : undefined });
    },
    /** The setup after the boot ended as `setup`. */
    finishSetup(setup: SetupResult) {
      const s = running();
      if (s) setState({ ...s, setup });
    },
    stopping: () => setState({ kind: 'stopping' }),
    /** Nothing runs: a stop ended. */
    stopped: () => setState({ kind: 'stopped' }),
  };
}

export type RunStateOwner = ReturnType<typeof createRunState>;
