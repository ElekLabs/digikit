// The file a followed log is written to (`wb log follow`, the desktop's Save, `dklog follow`): a `# ` line with the readable text of an event
// and, right after it, the event as one JSON object on a line of its own, with the host's time. `grep -v '^#' FILE` is a JSON-lines file.
import type { RuntimeEvent } from './runtime-log.ts';

const two = (n: number) => String(n).padStart(2, '0');

/** The local time as `2026-10-30T14:03:22.123` (the `host_time` of an event); without the milliseconds when `withMs` is false. */
export function isoLocal(at: number, withMs = true): string {
  const d = new Date(at);
  const day = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
  const time = `${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
  return `${day}T${time}${withMs ? `.${String(d.getMilliseconds()).padStart(3, '0')}` : ''}`;
}

/** The two lines of one event: `line` is its readable text, `at` the host time it was seen. */
export const eventFileLines = (line: string, event: RuntimeEvent, at: number): [string, string] => [
  `# ${line}`,
  JSON.stringify({ ...event, host_time: isoLocal(at) }),
];
