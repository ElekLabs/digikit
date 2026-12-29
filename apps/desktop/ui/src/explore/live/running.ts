// "Running now" as Explore shows it: the app's live measurement, the last windows of it and the switches. The
// measurement itself is `LiveRun`'s: this asks it, and keeps only what it said.
import { createEffect, createMemo, createSignal, onCleanup } from 'solid-js';
import { COST_SETTINGS } from '@digi/workbench-core/live/live-source.ts';
import { isMeasuring, type LiveRun, type LiveRunState } from '@digi/workbench-core/live/live-run.ts';
import type { LiveWindow } from '@digi/workbench-core/live/live-window.ts';
import { RECENT_WINDOWS, liveHighlight, recentFunctions, smoothedShares } from './live-highlight';

export type Running = ReturnType<typeof createRunning>;

/**
 * `shown`: the release on the page. What is measured is of the release that runs, and counts only while that is the
 * one shown. `watched`: the entry of the shown release's main processor function whose calls are wanted.
 */
export function createRunning(
  run: LiveRun | undefined,
  shown: () => string | undefined,
  watched: () => number | undefined,
  installDebug?: () => void,
) {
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
  const on = createMemo(() => isMeasuring(state()));
  /** The measured image is not of the shown release: its release, none when it is not a known one. */
  const elsewhere = createMemo(() => {
    const now = state();
    return now.name === 'measuring' && now.release !== shown() ? { release: now.release } : undefined;
  });
  const counted = createMemo(() => (elsewhere() ? [] : windows()));
  const cost = createMemo(() => {
    const now = state();
    return now.name === 'measuring' && !!now.cost;
  });
  // an entry of another release is another function in the one that runs. A memo: every state the run answers
  // would otherwise ask it again
  const toWatch = createMemo(() => (elsewhere() ? undefined : watched()));
  createEffect(() => void run?.watch(toWatch()));
  const recent = createMemo(() => recentFunctions(counted()));
  const cpus = createMemo(() => {
    const now = state();
    return now.name === 'measuring' ? now.measures.cpus : undefined;
  });
  // until the measurement answers, nothing is said of any processor
  const highlight = createMemo(() => liveHighlight(counted(), cpus()));
  const shares = createMemo(() => (cost() ? smoothedShares(counted()) : new Map<string, number>()));

  return {
    available: !!run,
    state,
    on,
    /** What runs stands in for the list's and the map's own answers. */
    shows: () => on() && !elsewhere(),
    elsewhere,
    cost,
    cpus,
    shares,
    /** The newest one, while something of the shown release is measured. */
    window: () => counted().at(-1),
    recent,
    highlight,
    /** The measurement was refused for the debug module, and it can be installed from here. */
    needsDebug: () => {
      const now = state();
      return !!installDebug && now.name === 'failed' && now.remedy === 'install-debug';
    },
    installDebug: () => installDebug?.(),
    // a switch asks the run itself where it is, so that two clicks in a row mean on and off
    toggle() {
      const now = run?.state();
      void (now && isMeasuring(now) ? run?.stop() : run?.start('main'));
    },
    toggleCost() {
      const now = run?.state();
      if (now?.name === 'measuring') void run?.showCost(now.cost ? undefined : COST_SETTINGS.normal);
    },
  };
}
