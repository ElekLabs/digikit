// What the workbench log holds: an entry, where it came from (its source) and how serious it is (its level). The vocabulary of every writer of the
// log (the desktop app, the site, the shared pages) and of every reader (the drawer, a page's banner).
import type { CodeAddress, RuntimeEvent } from '@digi/dk-session';
import { LOG_LEVELS, type LogLevel } from '../log-level.ts';

export { LOG_LEVELS, type LogLevel };

/** What the app logs about itself. */
export const APP_SOURCES = [
  'reload',
  'build',
  'firmware',
  'card',
  'transfer',
  'library',
  'reset',
  'workspace',
  'app',
] as const;
/** The origins of a runtime log: the emulator's and the real device's. */
export const ORIGINS = ['emulator', 'device'] as const;
export type Origin = (typeof ORIGINS)[number];
/** `emulator` is also the app's own entries about the emulator (health, faults, stalls, pause). */
export const LOG_SOURCES = [...APP_SOURCES, 'emulator', 'device'] as const;
export type LogSource = (typeof LOG_SOURCES)[number];

/** What an entry has when it comes from the runtime log of an origin (and not from the app). */
export interface RuntimeMeta {
  origin: Origin;
  /** The module that wrote the event; '' for the runtime itself. */
  module: string;
  /** The event, for the Save file; entries made from the log (a fault, a gap, a note) have none. */
  event?: RuntimeEvent;
  /** The readable line of the event (as `dklog` writes it), for the Save file. */
  line?: string;
}

export interface LogInput {
  source: LogSource;
  level: LogLevel;
  /** One line. */
  text: string;
  /** Longer output (a compiler log); shown when the entry is expanded. */
  detail?: string;
  /** The code addresses the text or the detail speaks of, the most telling first; the drawer links them. */
  addresses?: CodeAddress[];
  /** The operation that wrote the entry (a job's id): the entries of one run share it. */
  op?: string;
  /** What the writer says about the entry beyond its text, for a reader that acts on it (a banner's recovery button). Its owner types it. */
  data?: unknown;
  /** Set for the entries of a runtime log. */
  rt?: RuntimeMeta;
}
export interface LogEntry extends LogInput {
  id: number;
  /** ms since the epoch. */
  at: number;
}

/**
 * What a query selects: `all`; an app source (`reload`, `build`, `firmware`, `card`, `transfer`, `library`, `reset`, `workspace`, `app`) or `emulator` (the app's
 * entries about the emulator: health, faults, stalls); or an origin's runtime log, `emulator:all`, `emulator:runtime`, `emulator:mod:NAME`
 * and the same for `device`.
 */
export interface LogFilter {
  source: string;
  /** The least serious level shown: `error` shows errors only, `debug` shows everything. */
  level: LogLevel;
  /** Only the entries of this operation. */
  op?: string;
}
