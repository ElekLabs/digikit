// The move of module files from the flat modules/ folder into the kind folders, with the selection rewritten.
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

/**
 * Puts each module file of the store at its module path (docs/design/taxonomy.md, "Card layout"): the old flat layout `modules/<name>.dkm`, a file in the folder of another kind
 * (the module's kind changed), or a module a caller wants elsewhere (`want`: module id to store path). `install` runs it first; a view only reads, so a card in the old layout shows
 * its files as card-only rows until the first install. The module is identified by the id in the file's header, read from the card, never by its file name.
 * A file moves with RENAME (the data and its hash stay). When the new path holds a file with the same hash the old one is deleted; when it holds another file nothing changes
 * and the pair is reported in `conflicts` (and a `conflict` event).
 *
 * The selection record is not readable. It is written again from the file names of the last boot (LOADS, else MODULES: what the boot selected, in its order) when a moved
 * file is in it, or when a name of it is only known by the old flat file name of a module (an earlier run moved the files and stopped before it wrote the selection).
 * A selection the menu changed after the boot is therefore not touched by a run that moves nothing. A name that matches no file is reported (a `stale-selection` event).
 * A failed RENAME, DELETE or SELECT is thrown. A device without RENAME or READ is left as it is.
 */
export async function migrateModuleFolders(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  emit: Emit = () => {},
  want: ReadonlyMap<string, string> = new Map(),
): Promise<Migration> {
  const result: Migration = { moved: [], conflicts: [] };
  if (!hasCap(info, 'RENAME') || !hasCap(info, 'READ')) return result;
  const before = await listModules(s, info);
  const files = before.filter((e) => /^modules\/([^/]+\/)?[^/]+\.dkm$/.test(e.path));
  // the module of each file, by its header
  const ids = new Map<string, { id: string; group: Group }>();
  for (const e of files) {
    const h = await headerWithKeys(s, e.path).catch((err) => {
      if (err instanceof DkError && err.kind === 'device') return null;
      throw err;
    });
    const head = h && headerInfo(reader, h);
    if (head) ids.set(e.path, { id: head.name, group: head.group });
  }
  const at = new Map(before.map((e) => [e.path, e]));
  const moved = new Set<string>();
  for (const e of files) {
    const m = ids.get(e.path);
    if (!m) continue;
    let to: string;
    try {
      to = want.get(m.id) ?? modulePath(m.id, m.group);
    } catch (err) {
      if (err instanceof DkError && err.kind === 'request') continue; // an id too long for the layout stays where it is
      throw err;
    }
    if (to === e.path) continue;
    const there = at.get(to);
    if (there) {
      if (there.hash === e.hash && there.size === e.size) {
        emit({ event: 'delete', path: e.path, why: 'duplicate' });
        await s.delete(e.path);
        at.delete(e.path);
        moved.add(e.path);
        result.moved.push([e.path, to]);
      } else {
        emit({ event: 'conflict', id: m.id, path: e.path, to });
        result.conflicts.push({ id: m.id, path: e.path, to });
      }
      continue;
    }
    emit({ event: 'rename', path: e.path, to });
    await s.rename(e.path, to);
    at.delete(e.path);
    at.set(to, { ...e, path: to });
    moved.add(e.path);
    result.moved.push([e.path, to]);
  }
  // the selection, rebuilt from the last boot's names at the current paths
  const names = hasCap(info, 'LOADS')
    ? (await s.loadStates()).map((m) => m.name)
    : hasCap(info, 'MODULES')
      ? (await s.modules()).map((m) => m.name)
      : [];
  if (names.length === 0) return result;
  const leaf = (p: string): string => (p.split('/').pop() ?? p).slice(0, 27);
  const current = [...at.keys()].filter((p) => /^modules\/([^/]+\/)?[^/]+\.dkm$/.test(p));
  const byLeaf = new Map(current.map((p) => [leaf(p), p]));
  const where = new Map<string, string>(); // module id: current path
  for (const [old, m] of ids) where.set(m.id, result.moved.find(([from]) => from === old)?.[1] ?? old);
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

/** What to tell a person about files `migrateModuleFolders` could not move. */
export const conflictText = (conflicts: Migration['conflicts']): string =>
  conflicts
    .map(
      (c) =>
        `${c.id}: ${c.path} should be ${c.to}, which holds another file; nothing was uploaded for it (delete one of the two)`,
    )
    .join('; ');
