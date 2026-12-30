// The result line of a transfer run that ended without failing: what it did on the target, with the counts of files sent and skipped. A failure is
// the job's own line (jobs.ts); this is the line after it.
import type { LogLevel } from '../log-level.ts';

/** What the run knows when it ends: the busy label (Installing, Uploading, ...), the target, the events of the run and the text its bar ended with. */
export interface RunResult {
  what: string;
  target: string;
  /** The text the progress bar ended with (Modules mode). */
  message?: string;
  /** The events of the run, one line each. */
  lines: string[];
  /** A stopped run: what it did (`87 of 357 uploaded, 270 not sent`). */
  cancelled?: string;
}

export interface RunSummary {
  level: LogLevel;
  text: string;
  /** The lines of the run, one per line; none without any. */
  detail?: string;
}

const PAST: Record<string, string> = {
  Installing: 'installed',
  Restarting: 'restarted',
  Uploading: 'uploaded',
  Deleting: 'deleted',
  Creating: 'created a folder',
};

export function runSummary(run: RunResult): RunSummary {
  const detail = run.lines.length ? { detail: run.lines.join('\n') } : {};
  if (run.cancelled !== undefined)
    return {
      level: 'info',
      text: `${run.what.toLowerCase()} cancelled${run.cancelled ? `: ${run.cancelled}` : ''}`,
      ...detail,
    };
  // an upload run of the Samples mode: one line per file (`a: verified`)
  const files =
    run.what === 'Uploading' ? run.lines.filter((l) => /: (verified|not sent|failed|not finished)/.test(l)) : [];
  if (files.length) {
    const n = files.filter((l) => l.endsWith(': verified')).length;
    const text = `${PAST.Uploading} ${n} file${n === 1 ? '' : 's'} on ${run.target}${n === files.length ? ', verified' : ''}`;
    return { level: n === files.length ? 'info' : 'error', text, ...detail };
  }
  const sent = run.lines.filter((l) => /^Uploading .* bytes\)$/.test(l)).length;
  const skipped = run.lines.filter((l) => l.includes('already on the card')).length;
  const counts = [sent ? `sent ${sent}` : '', skipped ? `skipped ${skipped}` : ''].filter(Boolean).join(', ');
  const text = [`${PAST[run.what] ?? run.what.toLowerCase()} on ${run.target}`, counts, run.message ?? '']
    .filter(Boolean)
    .join(' · ');
  return { level: 'info', text, ...detail };
}
