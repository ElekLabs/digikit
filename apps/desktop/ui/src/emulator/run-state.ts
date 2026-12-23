// What the emulator is doing, and the one owner of it: stopped, a boot under way, running (with how the setup after its boot ended), or being
// stopped. Everything that asks "is the emulator loaded" (the planner's facts, the target's stop, the controls) reads it through `loaded`; the
// status the emulator reports (the device, the version) is another thing and says nothing about the run. The firmware changes it only through
// these verbs.
import { createSignal } from 'solid-js';

/**
 * How the setup after a boot ended: nothing to do or done (`done`), the defaults went on the card (`installed`), or a part of it failed
 * (`failed`: `what` could not be installed, `reason` says why). A failed setup leaves the emulator running core-only: it is a degraded start,
 * not a start that did not happen.
 */
export type SetupResult = 'done' | 'installed' | { kind: 'failed'; what: string; reason: string };

export type RunState =
  | { kind: 'stopped' }
  | { kind: 'booting' }
  | { kind: 'running'; setup: SetupResult | undefined }
  | { kind: 'stopping' };

export function createRunState() {
  const [state, setState] = createSignal<RunState>({ kind: 'stopped' });

  return {
    state,
    /** The emulator runs an image. */
    loaded: () => state().kind === 'running',
    /** How the setup of the running emulator ended; none while it has not ended, or nothing runs. */
    setup(): SetupResult | undefined {
      const s = state();
      return s.kind === 'running' ? s.setup : undefined;
    },
    /** A load begins: what ran before is gone. */
    booting: () => setState({ kind: 'booting' }),
    /** The controller loaded an image. A report of the status of the one that runs already keeps what the setup came to. */
    running() {
      const s = state();
      if (s.kind === 'stopping') return;
      if (s.kind !== 'running') setState({ kind: 'running', setup: undefined });
    },
    /** The setup after the boot ended as `setup`. */
    finishSetup(setup: SetupResult) {
      if (state().kind === 'running') setState({ kind: 'running', setup });
    },
    stopping: () => setState({ kind: 'stopping' }),
    /** Nothing runs: a stop ended, or a load that did not boot. */
    stopped: () => setState({ kind: 'stopped' }),
  };
}

export type RunStateOwner = ReturnType<typeof createRunState>;
