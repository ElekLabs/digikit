// The workbench log of the desktop: the errors not seen yet, the Follow choice and the Show filter over the entries of the app's LogStore. The Log instrument (LogPanel.tsx) shows it; the dock
// (layout.ts) says whether it is showing, and an entry that needs attention asks it to show the Log (`view`).
import { batch, createSignal, untrack } from 'solid-js';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import { LogStore } from '@digi/workbench-core/log/log-store.ts';
import type { LogEntry, LogInput, LogLevel, LogSource } from '@digi/workbench-core/log/log-entry.ts';
import { DEFAULT_SHOW, isLogLevel } from '@digi/workbench-core/log/log-filter.ts';
import { autoOpens } from './log-core';

const FOLLOW_KEY = 'digikit.logFollow';
const SHOW_KEY = 'digikit.logShow';

/** The part of the dock the log uses. */
export interface LogView {
  /** The Log is on screen now: only then is an error seen. */
  shown(): boolean;
  /** Show the Log on the side it lives on. */
  show(): void;
}

/** The view of a dock: the Log is shown when a side shows it. */
export function createLogView(dock: { shows(instrument: 'Log'): boolean; show(instrument: 'Log'): void }): LogView {
  return { shown: () => dock.shows('Log'), show: () => dock.show('Log') };
}

export interface LogReader {
  entries(): LogEntry[];
  unread(): number;
  /** The errors so far are seen (the Log is on screen). */
  markSeen(): void;
  followOn(): boolean;
  setFollowOn(on: boolean): void;
  /** The Show filter: the least serious level the panel shows. */
  show(): LogLevel;
  setShow(level: LogLevel): void;
  clear(): void;
}

export interface LogWriter {
  logInput(input: LogInput): void;
  logInputs(inputs: LogInput[]): void;
  logEvent(source: LogSource, level: LogLevel, text: string, detail?: string): void;
}

/** The desktop's Log over the app's store: what the drawer adds to the entries (the errors not seen, Follow, the Show filter) and the rule that shows it. */
export function createLog(
  storage: KeyValue,
  view: LogView,
  store: LogStore = new LogStore(),
): { log: LogReader; logWriter: LogWriter; logStore: LogStore } {
  const [seenId, setSeenId] = createSignal(0);
  const [followOn, setFollow] = createSignal(storage.get(FOLLOW_KEY) !== 'off');

  const [shown, setShown] = createSignal<LogLevel>(
    ((saved) => (isLogLevel(saved) ? saved : DEFAULT_SHOW))(storage.get(SHOW_KEY)),
  );

  const markSeen = () => setSeenId(store.lastId());

  const logInputs = (inputs: LogInput[]) =>
    batch(() => {
      store.writeMany(inputs);
      // what arrives while the Log is on screen is seen; an error opens it
      if (untrack(view.shown)) markSeen();
      else if (inputs.some(autoOpens)) {
        view.show();
        markSeen();
      }
    });
  const logInput = (input: LogInput) => logInputs([input]);

  return {
    logStore: store,
    log: {
      entries: store.entries,
      unread: () => store.unseenErrors(seenId()),
      markSeen: () => batch(markSeen),
      followOn,
      setFollowOn(on) {
        setFollow(on);
        storage.set(FOLLOW_KEY, on ? 'on' : 'off');
      },
      show: shown,
      setShow(level) {
        setShown(level);
        storage.set(SHOW_KEY, level);
      },
      clear: () => store.clear(),
    },
    logWriter: {
      logInput,
      logInputs,
      logEvent: (source, level, text, detail) => logInput({ source, level, text, ...(detail ? { detail } : {}) }),
    },
  };
}
