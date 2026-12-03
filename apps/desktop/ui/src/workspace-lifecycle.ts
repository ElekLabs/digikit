// The life of the open workspace: Closed, Opening, Open, Closing. `transition` is the pure rule; `createLifecycle` is the owner that holds the
// state and runs the steps of an open or a close inside it. A step that is asked in a state that does not allow it is refused (it never
// runs): there is one open or close at a time, and nothing is opened over a workspace that is closing.
import { createSignal } from 'solid-js';

export type LifeState = 'closed' | 'opening' | 'open' | 'closing';
export type LifeStep = 'open' | 'close';

/**
 * The state a step starts in, or nothing when the step is refused. An open may replace an open workspace (the old one is left inside the
 * step); a close of a closed workspace has nothing to do.
 */
export function begin(state: LifeState, step: LifeStep): LifeState | undefined {
  if (state === 'opening' || state === 'closing') return undefined;
  if (step === 'open') return 'opening';
  return state === 'open' ? 'closing' : undefined;
}

/** The state after a step: a close that worked leaves none; an open that worked leaves one; a failed one leaves what there was before. */
export function finish(before: LifeState, step: LifeStep, ok: boolean): LifeState {
  if (!ok) return before;
  return step === 'open' ? 'open' : 'closed';
}

export function createLifecycle() {
  const [state, setState] = createSignal<LifeState>('closed');
  return {
    state,
    /** A workspace is open and nothing opens or closes it now: the states a persist runs in. */
    isOpen: () => state() === 'open',
    /**
     * Run `work` as `step`; false when the step is refused (`work` is not called). `work` answers whether the step happened: one that was
     * cancelled, failed or threw leaves the state as it was.
     */
    async run(step: LifeStep, work: () => Promise<boolean>): Promise<boolean> {
      const before = state();
      const started = begin(before, step);
      if (!started) return false;
      setState(started);
      let happened = false;
      try {
        happened = await work();
      } finally {
        // an `opened` or `closed` call inside the step has already set the state it knows
        setState((now) => (now === started ? finish(before, step, happened) : now));
      }
      return happened;
    },
    /** A workspace is open without a step (the app's start accepted one, or a new one was accepted). */
    opened: () => setState('open'),
    closed: () => setState('closed'),
  };
}

export type Lifecycle = ReturnType<typeof createLifecycle>;
