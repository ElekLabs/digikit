// Which entries a filter shows: the source of the Source menu and the level of the Show filter.
import { LOG_LEVELS, type LogEntry, type LogFilter, type LogLevel, type Origin } from './log-entry.ts';

/** The choices of the panel's Show filter, most serious first, and what the app starts with. */
export const SHOW_LEVELS: readonly { level: LogLevel; label: string }[] = [
  { level: 'error', label: 'Errors only' },
  { level: 'warn', label: 'Warnings and above' },
  { level: 'info', label: 'Info and above' },
  { level: 'debug', label: 'All' },
];
export const DEFAULT_SHOW: LogLevel = 'info';
export const isLogLevel = (value: string | null): value is LogLevel => LOG_LEVELS.some((l) => l === value);
/** An entry is shown when it is at least as serious as the filter's level. */
export const showsLevel = (entry: LogLevel, shown: LogLevel): boolean =>
  LOG_LEVELS.indexOf(entry) <= LOG_LEVELS.indexOf(shown);

export const originKey = (origin: Origin, part: 'all' | 'runtime' | { module: string }): string =>
  typeof part === 'string' ? `${origin}:${part}` : `${origin}:mod:${part.module}`;

export function matchesSource(e: LogEntry, source: string): boolean {
  if (source === 'all') return true;
  const [origin, part, ...name] = source.split(':');
  if (part === undefined) return e.source === source && !e.rt;
  if (e.source !== origin) return false;
  if (part === 'all') return true;
  if (!e.rt) return false;
  return part === 'runtime' ? e.rt.module === '' : e.rt.module === name.join(':');
}

export const filterEntries = (entries: LogEntry[], filter: LogFilter): LogEntry[] =>
  entries.filter(
    (e) =>
      matchesSource(e, filter.source) &&
      showsLevel(e.level, filter.level) &&
      (filter.op === undefined || e.op === filter.op),
  );
