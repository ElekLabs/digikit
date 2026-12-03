// The refusal detail word of a live change, read back from the runtime's log (LIFECYCLE events, sent only while the debug module listens).
import { nameHash, runtimeEvent, type DkSession } from '@digi/dk-session';

/** The log's reader: a session's `readLog`, which a fake stands in for. */
export type LogReader = Pick<DkSession, 'readLog'>;

/** A place in the log: the sequence number of its newest event (-1: empty or unreadable). Take it before a change, so a refusal read after it is the change's own. */
export type LogMark = number;

/** The mark of the log now. */
export async function logMark(s: LogReader): Promise<LogMark> {
  try {
    const events = await s.readLog(true);
    return events.reduce((m, e) => Math.max(m, e.seq), -1);
  } catch {
    return -1;
  }
}

/**
 * The detail word of the latest refused step of the file at `path` (a LIFECYCLE event of its name hash that ended with an error status and carries a detail) after `mark`
 * (events of an earlier change are not this one's), or none when the log cannot be read (no debug module) or holds no such event.
 */
export async function refusalWord(s: LogReader, path: string, mark: LogMark = -1): Promise<number | undefined> {
  let events;
  try {
    events = await s.readLog(true);
  } catch {
    return undefined;
  }
  const hash = nameHash(path).toString(16).padStart(8, '0');
  for (let i = events.length - 1; i >= 0; i--) {
    if (events[i]!.seq <= mark) break;
    const e = runtimeEvent(events[i]!);
    if (e.kind !== 'LIFECYCLE' || e.fields.hash !== hash) continue;
    const { status, detail, phase } = e.fields;
    if (phase !== 'begin' && Number(status) < 0 && Number(detail) !== 0) return Number(detail) >>> 0;
  }
  return undefined;
}
