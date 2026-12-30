import { randomUUID } from 'node:crypto';
import { mkdirSync, readdirSync, renameSync, rmSync } from 'node:fs';
import path from 'node:path';

const code = (error: unknown) => (error as NodeJS.ErrnoException).code;

/**
 * Replaces a generated folder with a new one that is complete. `fill` writes into an empty folder beside `target` (the same file system) and returns false
 * when the result must not be used; then, and when it throws, `target` stays as it was. Runs at once are safe: each has its own folder and only complete
 * folders move to `target`. Between the two renames `target` does not exist for a moment.
 */
export async function replaceFolder(
  target: string,
  fill: (dir: string) => Promise<boolean>,
  rename: (from: string, to: string) => void = renameSync,
): Promise<boolean> {
  const parent = path.dirname(target);
  const prefix = `.${path.basename(target)}.tmp-`;
  const next = path.join(parent, `${prefix}${process.pid}-${randomUUID()}`);
  const old = `${next}.old`;
  mkdirSync(parent, { recursive: true });
  mkdirSync(next);
  try {
    if (!(await fill(next))) return false;
    swap(next, target, old, rename);
  } finally {
    rmSync(next, { recursive: true, force: true });
  }
  rmSync(old, { recursive: true, force: true });
  removeLeftovers(parent, prefix);
  return true;
}

function swap(next: string, target: string, old: string, rename: (from: string, to: string) => void): void {
  try {
    rename(target, old);
  } catch (error) {
    // No folder yet, or another run has just moved it aside.
    if (code(error) !== 'ENOENT') throw error;
  }
  try {
    rename(next, target);
  } catch (error) {
    // Another run moved its complete folder in first: that one stays.
    if (code(error) === 'ENOTEMPTY' || code(error) === 'EEXIST') return;
    try {
      rename(old, target);
    } catch (restore) {
      if (code(restore) !== 'ENOENT') throw restore;
    }
    throw error;
  }
}

/** Removes what a killed run left: folders whose process is gone. */
function removeLeftovers(parent: string, prefix: string): void {
  for (const name of readdirSync(parent)) {
    if (!name.startsWith(prefix)) continue;
    const pid = Number.parseInt(name.slice(prefix.length), 10);
    if (pid > 0 && !isRunning(pid)) rmSync(path.join(parent, name), { recursive: true, force: true });
  }
}

function isRunning(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return code(error) !== 'ESRCH';
  }
}
