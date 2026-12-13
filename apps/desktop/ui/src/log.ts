// The in-memory workbench log: its entries, the errors not seen yet and the Follow choice. The Log instrument (LogPanel.tsx) shows it; the dock
// (layout.ts) says whether it is showing, and an entry that needs attention asks it to show the Log (`view`).
import { batch, createSignal, untrack } from 'solid-js';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import {
  addEntries,
  autoOpens,
  clearEntries,
  DEFAULT_SHOW,
  isLogLevel,
  emptyLog,
  unseenErrors,
  type LogEntry,
  type LogInput,
  type LogLevel,
  type LogSource,
} from './log-core';

const FOLLOW_KEY = 'digikit.logFollow';
const SHOW_KEY = 'digikit.logShow';

/** The part of the dock the log uses. */
export interface LogView {
  /** The dock is on screen (a workspace page shows it). */
  visible(): boolean;
  /** A pane shows the Log now, and the dock is on screen: only then is an error seen. */
  shown(): boolean;
  /** Show the Log in a pane. */
  show(): void;
}

/** The view of a dock: the Log is shown when a pane has it and `visible` (the page that holds the dock is the one on screen). */
export function createLogView(
  dock: { shows(instrument: 'Log'): boolean; show(instrument: 'Log'): void },
  visible: () => boolean,
): LogView {
  return { visible, shown: () => visible() && dock.shows('Log'), show: () => dock.show('Log') };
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

export function createLog(storage: KeyValue, view: LogView): { log: LogReader; logWriter: LogWriter } {
  const [state, setState] = createSignal(emptyLog());
  const [seenId, setSeenId] = createSignal(0);
  const [followOn, setFollow] = createSignal(storage.get(FOLLOW_KEY) !== 'off');

  const [shown, setShown] = createSignal<LogLevel>(
    ((saved) => (isLogLevel(saved) ? saved : DEFAULT_SHOW))(storage.get(SHOW_KEY)),
  );

  const markSeen = () => setSeenId(untrack(state).nextId - 1);

  const logInputs = (inputs: LogInput[]) =>
    batch(() => {
      setState((current) => addEntries(current, inputs, Date.now()));
      // what arrives while the Log is on screen is seen; an error opens it. While the dock is not on screen (another page) nothing is
      // seen and nothing opens: the unread count stays for the status bar and the Log button, and the page does not change.
      if (untrack(view.shown)) markSeen();
      else if (untrack(view.visible) && inputs.some(autoOpens)) {
        view.show();
        markSeen();
      }
    });
  const logInput = (input: LogInput) => logInputs([input]);

  return {
    log: {
      entries: () => state().entries,
      unread: () => unseenErrors(state().entries, seenId()),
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
      clear: () => void setState(clearEntries),
    },
    logWriter: {
      logInput,
      logInputs,
      logEvent: (source, level, text, detail) => logInput({ source, level, text, ...(detail ? { detail } : {}) }),
    },
  };
}
