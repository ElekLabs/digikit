// An entry as text: the line the drawer's Copy and a page's Copy error put on the clipboard.
import type { LogLevel } from '../log-level.ts';
import type { LogEntry } from './log-entry.ts';

/** `error` and `warn` mark an entry; `debug` entries show only when the panel's Show filter is Debug. */
export const levelMark = (level: LogLevel): string => (level === 'error' ? ' ✕' : level === 'warn' ? ' !' : '');

export const two = (n: number) => String(n).padStart(2, '0');
/** HH:MM:SS in the local time. */
export function formatTime(at: number): string {
  const d = new Date(at);
  return `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
}

const TIME_WIDTH = 8;
const SOURCE_WIDTH = 8;
/** One entry as text; a detail follows on indented lines. */
export function entryText(e: LogEntry): string {
  const head = `${formatTime(e.at)}  ${(e.source + levelMark(e.level)).padEnd(SOURCE_WIDTH + 2)}${e.text}`;
  if (!e.detail) return head;
  const indent = ' '.repeat(TIME_WIDTH + 2);
  return `${head}\n${e.detail
    .trimEnd()
    .split('\n')
    .map((l) => indent + l)
    .join('\n')}`;
}

/** The text that Copy puts on the clipboard: the entries given (the visible ones), details included. */
export const copyText = (entries: LogEntry[]): string => entries.map(entryText).join('\n');
