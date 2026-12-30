// The browser console as a sink of the log, for the site (it has no drawer): warnings go to `console.warn`, errors to `console.error`, as written.
import type { LogEntry } from './log-entry.ts';
import type { LogStore } from './log-store.ts';

export const consoleLine = (e: LogEntry): string[] => [`[${e.source}] ${e.text}`, ...(e.detail ? [e.detail] : [])];

/** Write the warnings and errors of `store` to `out`; returns the function that stops it. */
export function logToConsole(store: LogStore, out: Pick<Console, 'warn' | 'error'> = console): () => void {
  return store.subscribe((added) => {
    for (const e of added) {
      if (e.level === 'error') out.error(...consoleLine(e));
      else if (e.level === 'warn') out.warn(...consoleLine(e));
    }
  });
}
