// "Running now" as Explore shows it: the app's live measurement, the last windows of it and the switches. The
// measurement itself is `LiveRun`'s: this asks it, and keeps only what it said.
import { createEffect, createMemo, createSignal, onCleanup } from 'solid-js';
import { COST_SETTINGS } from '@digi/workbench-core/live/live-source.ts';
import type { LiveRun, LiveRunState } from '@digi/workbench-core/live/live-run.ts';
import type { LiveWindow } from '@digi/workbench-core/live/live-window.ts';
import { RECENT_WINDOWS, liveHighlight, recentFunctions } from './live-highlight';

export type Running = ReturnType<typeof createRunning>;

/** `watched`: the entry of the main processor function whose calls are wanted. */
export function createRunning(run: LiveRun | undefined, watched: () => number | undefined) {
  const [state, setState] = createSignal<LiveRunState>(run?.state() ?? { name: 'idle' });
  const [windows, setWindows] = createSignal<LiveWindow[]>([]);
  /** The windows that still light something, after this state of the measurement. */
  const kept = (before: LiveWindow[], next: LiveRunState) => {
    if (next.name !== 'measuring') return [];
    if (!next.window || next.window.number === before.at(-1)?.number) return before;
    return [...before, next.window].slice(-RECENT_WINDOWS);
  };
  if (run)
    onCleanup(
      run.subscribe((next) => {
        setState(next);
        setWindows((before) => kept(before, next));
      }),
    );
  const on = createMemo(() => state().name === 'starting' || state().name === 'measuring');
  const cost = createMemo(() => {
    const now = state();
    return now.name === 'measuring' && !!now.cost;
  });
  createEffect(() => void run?.watch(watched()));
  const recent = createMemo(() => recentFunctions(windows()));
  const highlight = createMemo(() => liveHighlight(windows()));

  return {
    available: !!run,
    state,
    on,
    cost,
    /** The newest one, while something is measured. */
    window: () => windows().at(-1),
    recent,
    highlight,
    // a switch asks the run itself where it is, so that two clicks in a row mean on and off
    toggle() {
      const now = run?.state().name;
      void (now === 'starting' || now === 'measuring' ? run?.stop() : run?.start('main'));
    },
    toggleCost() {
      const now = run?.state();
      if (now?.name === 'measuring') void run?.showCost(now.cost ? undefined : COST_SETTINGS.normal);
    },
  };
}
