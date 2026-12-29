// The one owner of a live measurement: it alone starts and stops one. It runs one at a time, reads a window after each `windowMs`, and ends it
// when what it measures goes away (the target stops, reloads or restores, or another one is selected).
import { errorText } from '@digi/error-text';
import type { CodeNames } from './code-names.ts';
import {
  LiveRefusal,
  type CostSetting,
  type LiveProcessor,
  type LiveSession,
  type LiveSource,
  type Measures,
} from './live-source.ts';
import { summarizeWindow, type LiveWindow } from './live-window.ts';
import { createTurns } from './turns.ts';

export type LiveRunState =
  /** `ended`: why the last measurement ended by itself. */
  | { name: 'idle'; ended?: string }
  | { name: 'starting'; processor: LiveProcessor }
  | {
      name: 'measuring';
      processor: LiveProcessor;
      /** The release of the image that runs, whose code is measured; none when it is not a known one. */
      release?: string;
      measures: Measures;
      notes: string[];
      /** The last window; none until the first one closes. */
      window?: LiveWindow;
      /** The entry of the function whose calls are counted. */
      watching?: number;
      /** The cost setting asked for; `measures.share` says whether it is measured. */
      cost?: CostSetting;
    }
  | { name: 'stopping' }
  /** `refused`: the target cannot be measured, as `reason` says; `remedy`: what would let it. */
  | { name: 'failed'; reason: string; refused?: true; remedy?: LiveRefusal['remedy'] };

/** A measurement is on, or about to be: the target runs with instruments on it. */
export const isMeasuring = (state: LiveRunState) => state.name === 'starting' || state.name === 'measuring';

export interface LiveRunDeps {
  sources(): Promise<LiveSource[]>;
  /** The names of the running image, asked once per measurement. */
  names(): Promise<CodeNames>;
  /** What would be measured now: it changes with the target and each start of the emulator; undefined when nothing runs. */
  subject(): string | undefined;
  windowMs?: number;
  after?(ms: number, run: () => void): () => void;
  now?(): number;
}

export type LiveRun = ReturnType<typeof createLiveRun>;

const WINDOW_MS = 1000;
const GONE = 'The target stopped or changed.';

const timer = (ms: number, run: () => void) => {
  const id = setTimeout(run, ms);
  return () => clearTimeout(id);
};

export function createLiveRun(deps: LiveRunDeps) {
  const after = deps.after ?? timer;
  const now = deps.now ?? (() => performance.now());
  const windowMs = deps.windowMs ?? WINDOW_MS;
  const inTurn = createTurns();
  const listeners = new Set<(state: LiveRunState) => void>();
  let state: LiveRunState = { name: 'idle' };
  let running:
    | {
        session: LiveSession;
        names: CodeNames;
        subject: string;
        processor: LiveProcessor;
        readAt: number;
        windows: number;
      }
    | undefined;
  let watched: number | undefined;
  let cost: CostSetting | undefined;
  let cancelTick: (() => void) | undefined;

  const set = (next: LiveRunState) => {
    state = next;
    for (const listener of listeners) listener(state);
  };
  const cancel = () => {
    cancelTick?.();
    cancelTick = undefined;
  };
  const measuring = (window?: LiveWindow): LiveRunState => ({
    name: 'measuring',
    processor: running!.processor,
    release: running!.names.release,
    measures: running!.session.measures(),
    notes: running!.session.notes(),
    window,
    watching: watched,
    cost,
  });
  const window = () => (state.name === 'measuring' ? state.window : undefined);
  const arm = () => {
    cancel();
    cancelTick = after(windowMs, () => void tick());
  };

  /** Close the running measurement, if any, and settle in `next`. */
  const end = async (next: LiveRunState) => {
    cancel();
    if (running) {
      const { session } = running;
      running = undefined;
      // cost slows the emulator: the next measurement starts without it
      cost = undefined;
      set({ name: 'stopping' });
      await session.close();
    }
    set(next);
  };

  const tick = () =>
    inTurn(async () => {
      const run = running;
      if (!run) return;
      const gone = () => deps.subject() !== run.subject;
      try {
        if (gone()) return await end({ name: 'idle', ended: GONE });
        const reading = await run.session.read();
        if ('lost' in reading) return await end({ name: 'idle', ended: `The measurement ended: ${reading.lost}.` });
        const readAt = now();
        const changed = await run.names.refresh();
        const closed = await summarizeWindow(reading, run.names, {
          number: ++run.windows,
          durationMs: readAt - run.readAt,
          processor: run.processor,
          measures: run.session.measures(),
        });
        run.readAt = readAt;
        if (gone()) return await end({ name: 'idle', ended: GONE });
        set(measuring(changed ? { ...closed, modulesChanged: true } : closed));
        arm();
      } catch (error) {
        // a call that fails because the emulator is gone is not a failure of the measurement
        await end(gone() ? { name: 'idle', ended: GONE } : { name: 'failed', reason: errorText(error) });
      }
    });

  return {
    state: (): LiveRunState => state,
    subscribe(listener: (state: LiveRunState) => void): () => void {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    /** Measure `processor`; a second start of the same one changes nothing. */
    start: (processor: LiveProcessor = 'main') =>
      inTurn(async () => {
        if (running?.processor === processor) return;
        if (running) await end({ name: 'idle' });
        const subject = deps.subject();
        if (subject === undefined) return set({ name: 'failed', reason: 'Nothing runs on the target.' });
        set({ name: 'starting', processor });
        try {
          const source = (await deps.sources()).find((s) => s.processor === processor);
          if (!source) throw new Error(`Nothing on this target can measure its ${processor} processor yet.`);
          const names = await deps.names();
          await names.refresh();
          const session = await source.open();
          running = { session, names, subject, processor, readAt: now(), windows: 0 };
          if (deps.subject() !== subject) return await end({ name: 'idle', ended: GONE });
          if (cost) await session.cost(cost);
          if (watched !== undefined) await session.watch(watched);
          set(measuring());
          arm();
        } catch (error) {
          const refusal = error instanceof LiveRefusal ? { refused: true as const, remedy: error.remedy } : {};
          await end({ name: 'failed', reason: errorText(error), ...refusal });
        }
      }),
    stop() {
      cancel();
      return inTurn(() => end({ name: 'idle' }));
    },
    /** Count the calls of the function at `entry` of the measured processor; undefined: of none. */
    watch: (entry: number | undefined) =>
      inTurn(async () => {
        watched = entry;
        if (!running) return;
        try {
          await running.session.watch(entry);
          set(measuring(window()));
        } catch (error) {
          await end({ name: 'failed', reason: errorText(error) });
        }
      }),
    /** Measure the cost of the running code too, at `setting`; undefined: no longer. It can change while a measurement runs. */
    showCost: (setting: CostSetting | undefined) =>
      inTurn(async () => {
        cost = setting;
        if (!running) return;
        try {
          await running.session.cost(setting);
          set(measuring(window()));
        } catch (error) {
          await end({ name: 'failed', reason: errorText(error) });
        }
      }),
    /** The target or the emulator changed: end a measurement of what was there before. */
    subjectChanged: () =>
      inTurn(async () => {
        if (running && deps.subject() !== running.subject) await end({ name: 'idle', ended: GONE });
      }),
  };
}
