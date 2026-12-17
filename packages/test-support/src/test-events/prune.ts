import { existsSync, mkdirSync, readdirSync, statSync, unlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export const KEEP_MS = 7 * 24 * 3600_000;
export const CAP_BYTES = 500 * 1024 * 1024;
export const PRUNE_EVERY_MS = 10 * 60_000;

/** The file operations pruning uses, so a test gives fakes. */
export interface PruneFs {
  list(dir: string): string[];
  stat(file: string): { size: number; mtimeMs: number } | undefined;
  remove(file: string): void;
  /** Modification time of the stamp file (undefined when absent), and touching it. */
  stampTime(file: string): number | undefined;
  touch(file: string): void;
}

export const realPruneFs: PruneFs = {
  list: (dir) => {
    try {
      return readdirSync(dir);
    } catch {
      return [];
    }
  },
  stat: (file) => {
    try {
      const s = statSync(file);
      return { size: s.size, mtimeMs: s.mtimeMs };
    } catch {
      return undefined;
    }
  },
  remove: (file) => unlinkSync(file),
  stampTime: (file) => {
    try {
      return statSync(file).mtimeMs;
    } catch {
      return undefined;
    }
  },
  touch: (file) => {
    mkdirSync(join(file, '..'), { recursive: true });
    if (existsSync(file)) utimesSync(file, new Date(), new Date());
    else writeFileSync(file, '');
  },
};

// Files the reporter writes: its logs (and their `.1` rotation) and progress files.
const OURS = /^(tests(-\d+)?\.jsonl(\.1)?|progress-\d+\.json(\.tmp)?|\d+\.jsonl(\.1)?)$/;

/** Every reporter file under `<out>/test-events` and `<out>/runs/nx/*`. */
export function eventFiles(out: string, io: PruneFs): string[] {
  const files = io.list(join(out, 'test-events')).map((f) => join(out, 'test-events', f));
  for (const d of io.list(join(out, 'runs/nx')))
    if (!d.endsWith('.log')) files.push(...io.list(join(out, 'runs/nx', d)).map((f) => join(out, 'runs/nx', d, f)));
  return files.filter((f) => OURS.test(f.slice(f.lastIndexOf('/') + 1)));
}

/**
 * Deletes reporter files older than `keepMs`, then the oldest until the total is within `capBytes`. `keep` (the
 * calling writer's own files) is never removed. Returns the removed files.
 */
export function prune(
  out: string,
  now: number,
  io: PruneFs,
  keep: string[] = [],
  { keepMs = KEEP_MS, capBytes = CAP_BYTES } = {},
): string[] {
  const known = eventFiles(out, io)
    .map((file) => ({ file, stat: io.stat(file) }))
    .flatMap((e) => (e.stat ? [{ file: e.file, size: e.stat.size, mtimeMs: e.stat.mtimeMs }] : []))
    .toSorted((a, b) => a.mtimeMs - b.mtimeMs);
  const removed: string[] = [];
  let total = known.reduce((sum, e) => sum + e.size, 0);
  for (const e of known) {
    if (keep.includes(e.file)) continue;
    if (now - e.mtimeMs <= keepMs && total <= capBytes) continue;
    try {
      io.remove(e.file);
      removed.push(e.file);
      total -= e.size;
    } catch {
      // gone or busy: leave it
    }
  }
  return removed;
}

/** Prunes at most once per `PRUNE_EVERY_MS` per `out` directory (a stamp file under test-events); never throws. */
export function pruneIfDue(out: string, now: number, io: PruneFs = realPruneFs, keep: string[] = []): boolean {
  try {
    const stamp = join(out, 'test-events', '.pruned');
    const last = io.stampTime(stamp);
    if (last !== undefined && now - last < PRUNE_EVERY_MS) return false;
    io.touch(stamp);
    prune(out, now, io, keep);
    return true;
  } catch {
    return false;
  }
}
