// The entries of the log and their caps: what the store holds, as plain values.
import type { LogEntry, LogInput } from './log-entry.ts';

export interface LogState {
  entries: LogEntry[];
  /** Ids only grow, also after a clear, so a "seen" mark never matches a later entry by mistake. */
  nextId: number;
}

/** The log keeps this many entries of the app; the oldest go first. */
export const LOG_CAP = 500;
/** The same for the runtime log of each origin (the device's ring holds 512 events). */
export const RUNTIME_CAP = 2000;

export const emptyLog = (): LogState => ({ entries: [], nextId: 1 });

/** The entries that share a cap: the app's, and each origin's runtime log. */
const bucket = (e: LogInput): string => (e.rt ? `rt:${e.rt.origin}` : 'app');
const capOf = (b: string): number => (b === 'app' ? LOG_CAP : RUNTIME_CAP);

/** Add entries received at `at` (a batch from one poll). */
export function addEntries(state: LogState, inputs: LogInput[], at: number): LogState {
  if (inputs.length === 0) return state;
  let nextId = state.nextId;
  let entries = [...state.entries, ...inputs.map((input): LogEntry => ({ ...input, id: nextId++, at }))];
  const count = new Map<string, number>();
  for (const e of entries) count.set(bucket(e), (count.get(bucket(e)) ?? 0) + 1);
  const drop = new Map([...count].map(([b, n]) => [b, n - capOf(b)] as const).filter(([, over]) => over > 0));
  if (drop.size)
    entries = entries.filter((e) => {
      const over = drop.get(bucket(e));
      if (!over) return true;
      drop.set(bucket(e), over - 1);
      return false;
    });
  return { entries, nextId };
}

export const addEntry = (state: LogState, input: LogInput, at: number): LogState => addEntries(state, [input], at);

export const clearEntries = (state: LogState): LogState => ({ entries: [], nextId: state.nextId });

/** Errors logged after the entry `seenId` (the last one on screen when the drawer was open): the error count of the status bar. */
export const unseenErrors = (entries: LogEntry[], seenId: number): number =>
  entries.filter((e) => e.level === 'error' && e.id > seenId).length;
