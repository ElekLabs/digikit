// A line of a running job as a log entry: its start, a note, its end, a library result. Library and emulator jobs have their own source; target jobs are `transfer`.
import type { JobLogLine } from '../jobs/jobs.ts';
import type { LogInput, LogSource } from './log-entry.ts';

export function jobEntry(line: JobLogLine): LogInput {
  const source: LogSource = line.group === 'library' ? 'library' : line.group === 'emulator' ? 'emulator' : 'transfer';
  return {
    source,
    level: line.level,
    text: line.text,
    ...(line.detail ? { detail: line.detail } : {}),
    ...(line.job !== undefined ? { op: String(line.job) } : {}),
    ...(line.data !== undefined ? { data: line.data } : {}),
  };
}
