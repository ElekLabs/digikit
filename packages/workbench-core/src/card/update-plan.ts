// What the card files must become for a system package, the one brought or the one on the card: every service and port file of the card that the
// library has, digikit's own modules, and a module of another author that the package's runtime would refuse. A file of ours is replaced only when
// our build fits the package (fit.ts). Pure. The run is update.ts.
import { fileHashHex } from '@digi/dk-session';
import { leafName, servicePath, SERVICE_EXT } from './paths.ts';
import { resolveModules } from '../modules/install-plan.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import { headerInfo, isBuilt } from '../modules/library-module.ts';
import { tableHead, type CardFile } from './contents.ts';
import { buildFits, portsFit } from './fit.ts';
import { matchCard } from './match.ts';
import { builtRuntime, moduleFacts, resolveServices, type RuntimeIdentity } from '../modules/services.ts';
import type { BuiltModule, InstallDeps, LibraryModule } from '../modules/transfer-types.ts';

export const isOwnModule = (id: string): boolean => id.startsWith('digikit/');

/** The sector of the store: a file takes whole sectors. */
const SECTOR = 512;
const onCardBytes = (size: number): number => Math.ceil(size / SECTOR) * SECTOR;

export interface CardEntry {
  path: string;
  size: number;
  hash: string;
}

/** One file to write. `replaces` is the size of the file at the path now (0: none). */
export interface CardWrite {
  id: string;
  path: string;
  bytes: Uint8Array;
  replaces: number;
}

export type NotUpdatedReason =
  'no build for this version' | 'did not build' | 'no matching service' | 'needs the update' | 'copy' | 'unreadable';

export interface NotUpdated {
  name: string;
  reason: NotUpdatedReason;
}

export interface CardUpdatePlan {
  /** In write order: port file, services, modules. */
  writes: CardWrite[];
  /** The files that LIST says hold the bytes already: the run reads each back before it believes that. */
  kept: CardWrite[];
  /** The modules whose file is replaced. */
  updated: string[];
  notUpdated: NotUpdated[];
}

export interface CardUpdateInput {
  /** The module files of the card. */
  modules: CardFile[];
  /** The service and port files of the card. */
  providers: CardEntry[];
  library: LibraryModule[];
  /** The ids that have a source but did not build. */
  failed: string[];
  deps: InstallDeps;
  reader: HeaderReader;
  /**
   * What the card files must fit: the runtime version and service ABI of the package that is brought, else of the one on the card, never those of
   * the flashed core.
   */
  target: RuntimeIdentity;
}

/** The header of a damaged file says whose it is, when it decodes. */
const headOf = (file: CardFile): Uint8Array => tableHead(file) ?? new Uint8Array(0);

/** Whose the file is: by its header, else by the path that only a module of ours has (modules/<kind>/digikit-<name>.dkm). */
function moduleId(card: CardFile, reader: HeaderReader): string | undefined {
  const own = /^modules\/[^/]+\/digikit-([^/]+)\.dkm$/.exec(card.path);
  return headerInfo(reader, headOf(card))?.name ?? (own ? `digikit/${own[1]}` : undefined);
}

/** Whether the target loads the file that is on the card. */
function accepted(card: CardFile, id: string, reader: HeaderReader, deps: InstallDeps, target: RuntimeIdentity) {
  if (!buildFits({ builtFor: builtRuntime(reader, headOf(card)) }, target)) return false;
  const facts = moduleFacts(reader, id, headOf(card));
  return !resolveServices([facts], deps.services, target, deps.runtimeServices, deps.ports).refused.length;
}

/** The ids whose build the plan needs: digikit's own, and a module of another author that the target would refuse. Nothing else is compiled. */
export const buildsWanted = (
  modules: CardFile[],
  reader: HeaderReader,
  deps: InstallDeps,
  target: RuntimeIdentity,
): string[] => [
  ...new Set(
    modules.flatMap((card) => {
      const id = moduleId(card, reader);
      return id && (isOwnModule(id) || !accepted(card, id, reader, deps, target)) ? [id] : [];
    }),
  ),
];

export function planCardUpdate(input: CardUpdateInput): CardUpdatePlan {
  const { modules, providers, library, failed, deps, reader, target } = input;
  const ids = new Map(modules.map((c) => [c.path, moduleId(c, reader)]));
  const matches = matchCard(
    modules.map((c) => ({ path: c.path, header: ids.get(c.path) ? { id: ids.get(c.path)! } : 'unreadable' })),
    library,
  );

  const notUpdated: NotUpdated[] = [];
  const going: { card: CardFile; module: BuiltModule }[] = [];
  for (const card of modules) {
    const id = ids.get(card.path);
    if (!id) {
      notUpdated.push({ name: leafName(card.path), reason: 'unreadable' });
      continue;
    }
    const own = isOwnModule(id);
    // only a file of ours is written over when it is damaged, or not a module file at all
    const damaged = card.state === 'damaged' || card.state === 'foreign';
    if (damaged && !own) {
      notUpdated.push({ name: id, reason: 'unreadable' });
      continue;
    }
    const fits = !damaged && accepted(card, id, reader, deps, target);
    // a module of another author that the new version loads is left as it is
    if (!own && fits) continue;
    const match = matches.get(card.path)!;
    const leave = (reason: NotUpdatedReason) => void notUpdated.push({ name: id, reason });
    // the only file of a module is the module, wherever it is: it is replaced in its place
    if (match.kind === 'secondCopy') leave('copy');
    else if (match.kind !== 'module' || !isBuilt(match.module))
      leave(failed.includes(id) ? 'did not build' : 'no build for this version');
    else going.push({ card, module: match.module });
  }

  const by = new Map(going.map(({ module }) => [module.id, module]));
  const resolved = resolveModules(reader, [...by.keys()], by, deps, target);
  const refused = new Set(resolved.refused.map((r) => r.module));
  // a build of ours that the package on the card does not take stays as it is: the package has to be brought first
  for (const { module, kind } of resolved.refused)
    notUpdated.push({
      name: module,
      reason: kind === 'runtime-build' || kind === 'fingerprint' ? 'needs the update' : 'no matching service',
    });

  const writes: CardWrite[] = [];
  const kept: CardWrite[] = [];
  const held = new Map(providers.map((c) => [c.path, c]));
  const write = (id: string, path: string, bytes: Uint8Array, there: CardEntry | undefined): boolean => {
    if ([...writes, ...kept].some((w) => w.path === path)) return false;
    const listed = !!there && there.size === bytes.length && there.hash === fileHashHex(bytes);
    (listed ? kept : writes).push({ id, path, bytes, replaces: there?.size ?? 0 });
    return !listed;
  };
  /** A file of the card that is not ours byte for byte, and our build does not fit the package: it stays. */
  const stays = (name: string, path: string, bytes: Uint8Array): void => {
    const there = held.get(path);
    if (there && there.hash !== fileHashHex(bytes)) notUpdated.push({ name, reason: 'needs the update' });
  };
  // the port file first: the services resolve their firmware names from it
  for (const p of deps.ports)
    if (!portsFit(deps.services, target)) stays(`${p.stem} port file`, p.path, p.bytes);
    else if (held.has(p.path) || resolved.port?.path === p.path) write(p.stem, p.path, p.bytes, held.get(p.path));
  // what an updated module needs, then every other service of the card that the library has
  for (const s of resolved.order) write(s.stem, servicePath(s.stem), s.bytes, held.get(servicePath(s.stem)));
  for (const s of deps.services) {
    const path = servicePath(s.stem);
    if (!buildFits(s, target)) stays(`${s.stem} service`, path, s.bytes);
    else if (held.has(path)) write(s.stem, path, s.bytes, held.get(path));
  }
  for (const c of providers)
    if (c.path.endsWith(SERVICE_EXT) && !deps.services.some((s) => servicePath(s.stem) === c.path))
      notUpdated.push({ name: `${leafName(c.path)} service`, reason: 'no build for this version' });
  const updated: string[] = [];
  for (const { card, module } of going)
    if (!refused.has(module.id) && write(module.id, card.path, module.bytes, card)) updated.push(module.id);
  return {
    writes,
    kept,
    updated: updated.toSorted(),
    notUpdated: notUpdated.toSorted((a, b) => a.name.localeCompare(b.name)),
  };
}

/** The free bytes the writes need when done in order: a new file is written before the one it replaces is free. */
export function roomNeeded(writes: readonly { bytes: { length: number }; replaces: number }[]): number {
  let taken = 0;
  let peak = 0;
  for (const w of writes) {
    const size = onCardBytes(w.bytes.length);
    peak = Math.max(peak, taken + size);
    taken += size - onCardBytes(w.replaces);
  }
  return peak;
}
