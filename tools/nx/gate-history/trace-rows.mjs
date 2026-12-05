// The reading side of one gate run's trace dir: JSON-lines files, and the per-task times of nx-profile.json joined with the emulator
// slot spans of slots-trace.json. One parser for both; the summary and the selection report read it.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export const readJsonLines = (file) =>
  existsSync(file)
    ? readFileSync(file, 'utf8')
        .split('\n')
        .filter(Boolean)
        .flatMap((line) => {
          try {
            return [JSON.parse(line)];
          } catch {
            return []; // a torn line from a killed task
          }
        })
    : [];

/** The Nx profile events of a run dir (`[]` without one). */
export const readProfile = (dir) => {
  const file = join(dir, 'nx-profile.json');
  return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : [];
};

/** The slot spans of a run dir (`wait` and `run`, `tid` = `project:target`, `dur` in microseconds). */
export const readSlots = (dir) => readJsonLines(join(dir, 'slots-trace.json'));

/** One row per Nx task of the run: `{ id, key, total, wait, run, start }` in seconds; `key` is `project:target`, `wait` the task's slot wait. */
export const taskRows = (profile, slots) => {
  const waitBy = new Map();
  for (const event of slots)
    if (event.name === 'wait') waitBy.set(event.tid, (waitBy.get(event.tid) ?? 0) + event.dur / 1e6);
  return profile
    .filter((event) => event.ph === 'X')
    .map((event) => {
      const total = event.dur / 1e6;
      const key = `${event.args?.target?.project}:${event.args?.target?.target}`;
      const wait = Math.min(total, waitBy.get(key) ?? 0);
      return { id: event.name, key, total, wait, run: total - wait, start: event.ts, end: event.ts + event.dur };
    });
};
