// The move of module files into their kind folders, with the selection rewritten.
import { DkError, DkSession, hasCap } from '@digi/dk-session';
import { modulePath, type Group } from './module-path.ts';
import { type HeaderReader } from './header-reader.ts';
import type { DkInfoFull } from '@digi/dk-session';
import type { Emit } from './transfer-types.ts';
import { headerInfo, flatModulePath } from './library-module.ts';
import { listModules, headerWithKeys } from './card-store.ts';

/** What `migrateModuleFolders` did and could not do. */
export interface Migration {
  /** The files renamed (old path, new path). */
  moved: [string, string][];
  /** Files whose new path holds another file: nothing was changed for them. */
  conflicts: { id: string; path: string; to: string }[];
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
}

/** Whether the device can move files and read their headers; without that the card is left as it is. */
const canMigrate = (info: DkInfoFull): boolean => hasCap(info, 'RENAME') && hasCap(info, 'READ');

const isModuleFile = (path: string): boolean => /^modules\/([^/]+\/)?[^/]+\.dkm$/.test(path);
const isFlat = (path: string): boolean => /^modules\/[^/]+\.dkm$/.test(path);

/**
 * The moves of module files to their module paths (docs/design/taxonomy.md, "Card layout"), from reads alone. Only two kinds of file move: one of the old flat layout
 * `modules/<name>.dkm` whose type is known, and one of a module of `want` (module id to store path) wherever it is. No other file moves between folders.
 * The module is identified by the id in the file's header, read from the card, never by its file name. When the new path holds another file the pair is in
 * `conflicts` (and a `conflict` event), and no file of a `want` module in conflict moves.
 */
export async function planMigration(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  emit: Emit = () => {},
  want: ReadonlyMap<string, string> = new Map(),
): Promise<MigrationPlan> {
  const plan: MigrationPlan = { moves: [], conflicts: [], ids: new Map(), paths: [] };
  if (!canMigrate(info)) return plan;
  const before = await listModules(s, info);
  const files = before.filter((e) => isModuleFile(e.path));
  // the module of each file, by its header
  const types = new Map<string, Group | null>();
  for (const e of files) {
    const h = await headerWithKeys(s, e.path).catch((err) => {
      if (err instanceof DkError && err.kind === 'device') return null;
      throw err;
    });
    const head = h && headerInfo(reader, h);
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
  const refused = new Set(plan.conflicts.map((c) => c.id).filter((id) => want.has(id)));
  plan.moves = plan.moves.filter((m) => !refused.has(m.id));
  const paths = new Set(before.map((e) => e.path));
  for (const m of plan.moves) {
    paths.delete(m.from);
    paths.add(m.to);
  }
  plan.paths = [...paths].filter(isModuleFile);
  return plan;
}

/**
 * Writes `plan`. A file moves with RENAME (the data and its hash stay); a duplicate is deleted.
 *
 * The selection record is not readable. It is written again from the file names of the last boot (LOADS, else MODULES: what the boot selected, in its order) when a moved
 * file is in it, or when a name of it is only known by the old flat file name of a module (an earlier run moved the files and stopped before it wrote the selection).
 * A selection the menu changed after the boot is therefore not touched by a run that moves nothing. A name that matches no file is reported (a `stale-selection` event).
 * A failed RENAME, DELETE or SELECT is thrown. A device without RENAME or READ is left as it is.
 */
export async function applyMigration(
  s: DkSession,
  info: DkInfoFull,
  plan: MigrationPlan,
  emit: Emit = () => {},
): Promise<Migration> {
  const result: Migration = { moved: [], conflicts: plan.conflicts };
  if (!canMigrate(info)) return result;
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
  // the selection, rebuilt from the last boot's names at the current paths
  const names = hasCap(info, 'LOADS')
    ? (await s.loadStates()).map((m) => m.name)
    : hasCap(info, 'MODULES')
      ? (await s.modules()).map((m) => m.name)
      : [];
  if (names.length === 0) return result;
  const leaf = (p: string): string => (p.split('/').pop() ?? p).slice(0, 27);
  const byLeaf = new Map(plan.paths.map((p) => [leaf(p), p]));
  const where = new Map<string, string>(); // module id: current path
  for (const [old, id] of plan.ids) where.set(id, result.moved.find(([from]) => from === old)?.[1] ?? old);
  const byOldLeaf = new Map([...where].map(([id, p]) => [leaf(flatModulePath(id)), p]));
  const selection: string[] = [];
  const stale: string[] = [];
  let rewrite = false;
  for (const n of names) {
    const direct = where.get(n) ?? byLeaf.get(n.slice(0, 27));
    const old = byOldLeaf.get(n.slice(0, 27));
    const path = direct ?? old;
    if (path === undefined) stale.push(n);
    else selection.push(path);
    if (direct === undefined && old !== undefined) rewrite = true;
    if (path !== undefined && result.moved.some(([, to]) => to === path)) rewrite = true;
  }
  if (!rewrite) return result;
  if (stale.length) emit({ event: 'stale-selection', names: stale });
  if (selection.length) {
    emit({ event: 'select', paths: selection });
    await s.select(selection);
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
    .map(
      (c) =>
        `${c.id}: ${c.path} should be ${c.to}, which holds another file; nothing was uploaded for it (delete one of the two)`,
    )
    .join('; ');
