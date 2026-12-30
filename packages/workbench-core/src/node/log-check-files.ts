// The files of the log check of a command line tool (packages/dk-session/src/log-check.ts): the position it keeps between two commands of one target, and the
// full log of a command, saved beside the command's other output.
import fs from 'node:fs';
import path from 'node:path';
import type { LogMemory, LogPosition, LogReport } from '@digi/dk-session';

/**
 * The position of the log in FILE (a daemon's run directory or a device's folder): a missing or unreadable file is no position, a write replaces it whole.
 * No lock: `dk:dev` and `wb --emu` may share a run directory's file. Two commands that overlap both read from the same position, so both report the same span
 * (a duplicate report, never a lost one), and the file holds whichever position was written last; an older one only makes the next command report some events
 * again as "since the last command", which never fails it. A lock would make `wb` wait for a `dk:dev` call that holds the run directory for its whole run.
 */
export function fileLogMemory(file: string): LogMemory {
  return {
    async load() {
      try {
        const p = JSON.parse(fs.readFileSync(file, 'utf8')) as Partial<LogPosition> | null;
        return p !== null && typeof p === 'object' && 'last' in p && 'boot' in p ? (p as LogPosition) : undefined;
      } catch {
        return undefined;
      }
    },
    async save(position) {
      fs.mkdirSync(path.dirname(file), { recursive: true });
      const tmp = `${file}.${process.pid}.tmp`;
      fs.writeFileSync(tmp, JSON.stringify(position));
      fs.renameSync(tmp, file);
    },
  };
}

/** The decoded events the command read, in FILE; nothing is written for a command that read none. Returns the file or undefined. */
export function saveFullLog(report: LogReport, file: string): string | undefined {
  if (report.full.length === 0) return undefined;
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, `${report.full.join('\n')}\n`);
  return file;
}
