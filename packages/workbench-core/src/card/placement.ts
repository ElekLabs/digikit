// The move of module files into their kind folders, with the selection rewritten.
import { DkError, DkSession, hasCap } from '@digi/dk-session';
import { modulePath, type Group } from '../modules/module-path.ts';
import { type HeaderReader } from '../modules/header-reader.ts';
import type { DkInfoFull } from '@digi/dk-session';
import type { Emit } from '../modules/transfer-types.ts';
import { headerInfo, flatModulePath } from '../modules/library-module.ts';
import { listModules } from './paths.ts';
import { readCardFile } from './read.ts';
import { onCardFile } from './contents.ts';
import { loadsName } from '../modules/loads-name.ts';
import { noteMoves } from './kept-update.ts';

/** What `migrateModuleFolders` did and could not do. */
export interface Migration {
  /** The files renamed (old path, new path). */
  moved: [string, string][];
  /**
   * Files whose new path holds another file, or (`files`) whose move needs the selection written again while a name of the last boot fits more than one of `files`: nothing
   * was changed for them.
   */
  conflicts: {
    id: string;
    path: string;
    to: string;
    files?: string[];
    /** The module's own path holds no file, so nothing is written for the module; else only the misplaced file is left. */
    blocks?: true;
  }[];
}

/** What `planMigration` found by reading the card, for `applyMigration` to write. */
export interface MigrationPlan {
  /** In order; `duplicate`: the new path holds the same file, so the old one is deleted. */
  moves: { id: string; from: string; to: string; duplicate: boolean }[];
  conflicts: Migration['conflicts'];
  /** The module of each file read, by its path before the moves. */
  ids: Map<string, string>;
  /** The module files of the card after all of `moves`. */
  paths: string[];
  /** The selection to write after `moves` (`stale`: names that match no file); `null`: it is not written. */
  selection: { paths: string[]; stale: string[] } | null;
}

/** Whether the device can move files and read their headers; without that the card is left as it is. */
const canMigrate = (info: DkInfoFull): boolean => hasCap(info, 'RENAME') && hasCap(info, 'READ');

const isModuleFile = (path: string): boolean => /^modules\/([^/]+\/)?[^/]+\.dkm$/.test(path);
const isFlat = (path: string): boolean => /^modules\/[^/]+\.dkm$/.test(path);

/** Whether a module file may not be where it belongs: from paths and ids that are read already, so that a card in order costs no request. */
export const anyMisplaced = (
  files: readonly { path: string; id?: string }[],
  want: ReadonlyMap<string, string>,
): boolean => files.some((f) => isFlat(f.path) || (want.get(f.id ?? '') ?? f.path) !== f.path);

/**
 * The moves of module files to their module paths (docs/design/taxonomy.md, "Card layout"), from reads alone. Only two kinds of file move: one of the old flat layout
 * `modules/<name>.dkm` whose type is known, and one of a module of `want` (module id to store path) wherever it is. No other file moves between folders.
 * The module is identified by the id in the file's header, read from the card, never by its file name. When the new path holds another file the pair is in
 * `conflicts` (and a `conflict` event): that file stays where it is.
 */
export async function planMigration(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  emit: Emit = () => {},
  want: ReadonlyMap<string, string> = new Map(),
): Promise<MigrationPlan> {
  const plan: MigrationPlan = { moves: [], conflicts: [], ids: new Map(), paths: [], selection: null };
  if (!canMigrate(info)) return plan;
  const before = await listModules(s, info);
  const files = before.filter((e) => isModuleFile(e.path));
  // the module of each file, by its header
  const types = new Map<string, Group | null>();
  for (const e of files) {
    // a damaged file moves only when it is wanted: it is written again where it goes
    const wanted = (bytes: Uint8Array) => {
      const header = headerInfo(reader, bytes);
      return header && want.has(header.name) ? header : null;
    };
    const head = onCardFile(await readCardFile(s, reader, e), {
      whole: (f) => headerInfo(reader, f.head),
      damaged: (f) => wanted(f.head),
      foreign: () => null,
      unread: () => null,
    });
    if (!head) continue;
    plan.ids.set(e.path, head.name);
    types.set(e.path, head.group);
  }
  const at = new Map(before.map((e) => [e.path, e]));
  for (const e of files) {
    const id = plan.ids.get(e.path);
    if (id === undefined) continue;
    let to = want.get(id);
    if (to === undefined) {
      const group = types.get(e.path);
      if (!group || !isFlat(e.path)) continue;
      try {
        to = modulePath(id, group);
      } catch (err) {
        if (err instanceof DkError && err.kind === 'request') continue; // an id too long for the layout stays where it is
        throw err;
      }
    }
    if (to === e.path) continue;
    const there = at.get(to);
    const duplicate = !!there && there.hash === e.hash && there.size === e.size;
    if (there && !duplicate) {
      emit({ event: 'conflict', id, path: e.path, to });
      plan.conflicts.push({ id, path: e.path, to });
      continue;
    }
    at.delete(e.path);
    if (!there) at.set(to, { ...e, path: to });
    plan.moves.push({ id, from: e.path, to, duplicate });
  }
  await planSelection(
    s,
    info,
    plan,
    files.map((e) => e.path),
    emit,
  );
  const paths = new Set(before.map((e) => e.path));
  for (const m of plan.moves) {
    paths.delete(m.from);
    paths.add(m.to);
  }
  plan.paths = [...paths].filter(isModuleFile);
  return plan;
}

/**
 * The selection record is not readable. It is written again from the file names of the last boot (LOADS, else MODULES: what the boot selected, in its order) when a moved
 * file is in it, or when a name of it is only known by the old flat file name of a module (an earlier run moved the files and stopped before it wrote the selection).
 * A selection the menu changed after the boot is therefore not touched by a run that moves nothing.
 *
 * A name that fits more than one file means those whose header id MODULES lists. When that does not decide it, the selection is not written, and each move that the
 * selection would need to be written for is taken out of `plan` and put in its conflicts.
 */
async function planSelection(
  s: DkSession,
  info: DkInfoFull,
  plan: MigrationPlan,
  files: string[],
  emit: Emit,
): Promise<void> {
  const loaded = hasCap(info, 'MODULES') ? (await s.modules()).map((m) => m.name) : [];
  const names = hasCap(info, 'LOADS') ? (await s.loadStates()).map((m) => m.name) : loaded;
  if (names.length === 0) return;
  // the module files after the moves, each with the id in its header
  const after = new Map(files.map((p) => [p, plan.ids.get(p)]));
  for (const m of plan.moves) {
    after.delete(m.from);
    after.set(m.to, m.id);
  }
  const fits = (test: (path: string, id: string | undefined) => boolean): string[] =>
    [...after].filter(([p, id]) => test(p, id)).map(([p]) => p);
  const selection: string[] = [];
  const stale: string[] = [];
  const unsure: string[] = [];
  const unsureFiles = new Set<string>();
  const seen = new Map<string, number>();
  let oldName = false;
  for (const n of names) {
    let candidates = fits((_p, id) => id === n);
    // `n` can be a MODULES name, an id with a slash: it is cut, but has no path part to remove
    if (!candidates.length) candidates = fits((p) => loadsName(p) === n.slice(0, 27));
    let old = false;
    if (!candidates.length) {
      candidates = fits((_p, id) => id !== undefined && loadsName(flatModulePath(id)) === n.slice(0, 27));
      old = candidates.length > 0;
    }
    oldName ||= old;
    const nth = seen.get(n) ?? 0;
    seen.set(n, nth + 1);
    let picked = candidates;
    if (candidates.length > 1) {
      picked = candidates.filter((p) => loaded.includes(after.get(p) ?? ''));
      if (picked.length !== names.filter((o) => o === n).length) {
        unsure.push(n);
        for (const p of candidates) unsureFiles.add(p);
        continue;
      }
    }
    const path = picked[Math.min(nth, picked.length - 1)];
    if (path === undefined) stale.push(n);
    else selection.push(path);
  }
  const needed = (to: string): boolean => selection.includes(to) || unsureFiles.has(to);
  if (unsure.length) {
    const blocked = plan.moves.filter((m) => needed(m.to));
    plan.moves = plan.moves.filter((m) => !needed(m.to));
    for (const { id, from, to, duplicate } of blocked) {
      const blocks = duplicate ? {} : { blocks: true as const };
      const conflict = { id, path: from, to, files: [...unsureFiles].toSorted(), ...blocks };
      emit({ event: 'conflict', ...conflict });
      plan.conflicts.push(conflict);
    }
    // an earlier run's unfinished write: no move to leave out, and the write would drop or guess a name
    if (!blocked.length && oldName)
      emit({ event: 'stale-selection', reason: 'ambiguous', names: unsure, files: [...unsureFiles].toSorted() });
  } else if (oldName || plan.moves.some((m) => needed(m.to))) {
    plan.selection = { paths: selection, stale };
  }
}

/**
 * Writes `plan`: the planned selection, then the moves. The moves are written down in the record of a kept update first (`noteMoves`). A file moves with RENAME (the data and its hash stay); a duplicate is deleted. A name of the selection that
 * matches no file is reported (a `stale-selection` event). A failed RENAME, DELETE or SELECT is thrown. A device without RENAME or READ is left as it is.
 */
export async function applyMigration(
  s: DkSession,
  info: DkInfoFull,
  plan: MigrationPlan,
  emit: Emit = () => {},
): Promise<Migration> {
  const result: Migration = { moved: [], conflicts: plan.conflicts };
  if (!canMigrate(info)) return result;
  // the note first: a card too full for it refuses before the selection names paths that no file has
  if (plan.moves.length)
    await noteMoves(
      s,
      plan.moves.map(({ from, to }) => ({ from, to })),
    );
  // the selection before the moves (SELECT takes a path with no file): a run that stops now still has the files to move, so the next run does both again. The
  // other order is lost for good: LOADS gives names, and a moved file has the name that the old entry has
  if (plan.selection) {
    const { paths, stale } = plan.selection;
    if (stale.length) emit({ event: 'stale-selection', reason: 'missing', names: stale });
    if (paths.length) {
      emit({ event: 'select', paths });
      await s.select(paths);
    }
  }
  for (const { from, to, duplicate } of plan.moves) {
    if (duplicate) {
      emit({ event: 'delete', path: from, why: 'duplicate' });
      await s.delete(from);
    } else {
      emit({ event: 'rename', path: from, to });
      await s.rename(from, to);
    }
    result.moved.push([from, to]);
  }
  return result;
}

/** `planMigration`, then `applyMigration`. */
export async function migrateModuleFolders(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  emit: Emit = () => {},
  want: ReadonlyMap<string, string> = new Map(),
): Promise<Migration> {
  return applyMigration(s, info, await planMigration(s, reader, info, emit, want), emit);
}

/** What to tell a person about files `migrateModuleFolders` could not move. */
export const conflictText = (conflicts: Migration['conflicts']): string =>
  conflicts
    .map(({ id, path, to, files, blocks }) => {
      const why = files
        ? `but the selection cannot be written again: a selected file name fits ${files.join(' and ')}`
        : 'which holds another file';
      const then = blocks ? 'nothing was uploaded for it' : `${path} is left as it is`;
      return `${id}: ${path} should be ${to}, ${why}; ${then} (delete one of ${files ? 'them' : 'the two'})`;
    })
    .join('; ');
