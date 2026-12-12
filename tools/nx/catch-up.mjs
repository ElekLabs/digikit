// Catch-up after a main merge (docs/TESTING.md "Catch-up after a main merge"; step 8a of docs/plans/one-to-one-declarations.md). A PR was
// gated; main has moved and was merged into it. The device-test cache key of a half changes only when something it depends on changes, so
// the catch-up reruns the halves of the PR's last gate selection record on the merged head: Nx replays each half whose key is unchanged
// and reruns the others. No selection rule is involved. Pure: no git, no Nx.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { stripVTControlCharacters } from 'node:util';
import { FILE } from './selection-record.mjs';

/**
 * The gate record to catch up from: the newest owned selection (not itself a catch-up) whose commit `reaches` the merged head.
 * `records`: `[{ dir, record }]`, oldest first. Returns the entry, or `{ error }` naming why none fits.
 */
export const pickRecord = (records, { reaches = () => true } = {}) => {
  const owned = records.filter(({ record }) => record?.scope === 'owned' && record.halves?.length && !record.catchUp);
  if (!owned.length)
    return { error: 'no gate selection record with halves (gate this branch first: mise run test:all)' };
  const fits = owned.filter(({ record }) => reaches(record.commit));
  if (!fits.length)
    return { error: `no gate selection record is an ancestor of this head (newest: ${owned.at(-1).record.commit})` };
  return fits.at(-1);
};

/** The records under `root/<runs>` (`selection.json` of each run dir), oldest first by dir name. */
export const readRecords = (runsDir, onlyDir) =>
  existsSync(runsDir)
    ? (onlyDir ? [basename(onlyDir)] : readdirSync(runsDir))
        .sort()
        .map((d) => join(runsDir, d, FILE))
        .filter(existsSync)
        .flatMap((file) => {
          try {
            return [{ dir: file.slice(0, -FILE.length - 1), record: JSON.parse(readFileSync(file, 'utf8')) }];
          } catch {
            return [];
          }
        })
    : [];

/** The half ids to rerun: every half of the record, in its order. */
export const halvesToRerun = (record) => record.halves.map((h) => h.id);

// Nx's static output marks a replayed task `[local cache]` or `[remote cache]` on its `> nx run <id>` line.
const TASK_LINE = /^>\s+nx run (\S+?)(?:\s+\[(local|remote) cache\])?(?:\s+\[.*\])?\s*$/;

/** `{ id: 'hit' | 'rerun' }` for the halves `ids`, from Nx's static output; a half with no task line reads as rerun. */
export const cacheStatus = (output, ids) => {
  const hit = new Set();
  for (const line of output.split('\n')) {
    const m = TASK_LINE.exec(stripVTControlCharacters(line).trim());
    if (m?.[2]) hit.add(m[1]);
  }
  return Object.fromEntries(ids.map((id) => [id, hit.has(id) ? 'hit' : 'rerun']));
};

/** The report lines: one per half, then the totals. */
export const catchUpReport = (status, { from, to }) => {
  const ids = Object.keys(status);
  const hits = ids.filter((id) => status[id] === 'hit').length;
  return [
    ...ids.map((id) => `  catch-up ${status[id] === 'hit' ? 'hit  ' : 'rerun'} ${id}`),
    `test:subset: catch-up ${from}..${to}: ${hits} cache hits, ${ids.length - hits} reruns of ${ids.length} halves`,
  ];
};

/** `{ id: 'hit' | 'rerun' }` from the task keys on the head: a half is a hit when its key is in a cache (`inCache(hash)`); no key reads as rerun. */
export const explainStatus = (ids, hashes, inCache) =>
  Object.fromEntries(ids.map((id) => [id, hashes[id] && inCache(hashes[id]) ? 'hit' : 'rerun']));
