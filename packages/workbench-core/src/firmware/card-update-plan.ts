// What the card files must become for the system package that is brought: every service and port file of the card that the library has, digikit's own
// modules, and a module of another author that the package's runtime would refuse. Pure. The run is card-update.ts.
import { fileHashHex, runtimeAccepts } from '@digi/dk-session';
import { leafName, servicePath, SERVICE_EXT } from '../modules/card-store.ts';
import { resolveModules } from '../modules/install-plan.ts';
import { isWholeFile, type HeaderReader } from '../modules/header-reader.ts';
import { headerInfo, isBuilt } from '../modules/library-module.ts';
import { matchCard } from '../modules/match-card.ts';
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

/** A module file of the card with the header read from it. */
export interface CardModule extends CardEntry {
  header: Uint8Array;
  /** The card does not give the whole header table (`readCardHeader`). */
  unreadable?: true;
}

/** One file to write. `replaces` is the size of the file at the path now (0: none). */
export interface CardWrite {
  id: string;
  path: string;
  bytes: Uint8Array;
  replaces: number;
}

export type NotUpdatedReason =
  'no build for this version' | 'did not build' | 'no matching service' | 'newer on the card' | 'copy' | 'unreadable';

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
  modules: CardModule[];
  /** The service and port files of the card. */
  providers: CardEntry[];
  library: LibraryModule[];
  /** The ids that have a source but did not build. */
  failed: string[];
  deps: InstallDeps;
  reader: HeaderReader;
  /** What the card files must fit: the runtime version and service ABI of the package that is brought, never those of the runtime that is up. */
  target: RuntimeIdentity & { version: number };
}

const newer = (a: string, b: string): boolean => a.localeCompare(b, undefined, { numeric: true }) > 0;

export function planCardUpdate(input: CardUpdateInput): CardUpdatePlan {
  const { modules, providers, library, failed, deps, reader, target } = input;
  const info = new Map(modules.map((c) => [c.path, headerInfo(reader, c.header)]));
  const matches = matchCard(
    modules.map((c) => ({ path: c.path, header: info.get(c.path) ? { id: info.get(c.path)!.name } : 'unreadable' })),
    library,
  );
  /** Whether the target loads the file that is on the card. */
  const accepted = (card: CardModule, id: string): boolean => {
    const built = builtRuntime(reader, card.header);
    if (built && !runtimeAccepts(target.version, built)) return false;
    const facts = moduleFacts(reader, id, card.header);
    return !resolveServices([facts], deps.services, target, deps.runtimeServices, deps.ports).refused.length;
  };

  const notUpdated: NotUpdated[] = [];
  const going: { card: CardModule; module: BuiltModule }[] = [];
  for (const card of modules) {
    const header = info.get(card.path);
    if (!header) {
      notUpdated.push({ name: leafName(card.path), reason: 'unreadable' });
      continue;
    }
    const id = header.name;
    const own = isOwnModule(id);
    // cut short or on a bad sector: only a file of ours is written over
    const damaged = card.unreadable === true || !isWholeFile(header, card.size);
    if (damaged && !own) {
      notUpdated.push({ name: id, reason: 'unreadable' });
      continue;
    }
    const fits = !damaged && accepted(card, id);
    // a module of another author that the new version loads is left as it is
    if (!own && fits) continue;
    const match = matches.get(card.path)!;
    const leave = (reason: NotUpdatedReason) => void notUpdated.push({ name: id, reason });
    // the only file of a module is the module, wherever it is: it is replaced in its place
    if (match.kind === 'secondCopy') leave('copy');
    else if (match.kind !== 'module' || !isBuilt(match.module))
      leave(failed.includes(id) ? 'did not build' : 'no build for this version');
    else if (fits && newer(header.version, match.module.version)) leave('newer on the card');
    else going.push({ card, module: match.module });
  }

  const by = new Map(going.map(({ module }) => [module.id, module]));
  const resolved = resolveModules(reader, [...by.keys()], by, deps, target);
  const refused = new Set(resolved.refused.map((r) => r.module));
  for (const id of refused) notUpdated.push({ name: id, reason: 'no matching service' });

  const writes: CardWrite[] = [];
  const kept: CardWrite[] = [];
  const held = new Map(providers.map((c) => [c.path, c]));
  const write = (id: string, path: string, bytes: Uint8Array, there: CardEntry | undefined): boolean => {
    if ([...writes, ...kept].some((w) => w.path === path)) return false;
    const listed = !!there && there.size === bytes.length && there.hash === fileHashHex(bytes);
    (listed ? kept : writes).push({ id, path, bytes, replaces: there?.size ?? 0 });
    return !listed;
  };
  // the port file first: the services resolve their firmware names from it
  for (const p of deps.ports)
    if (held.has(p.path) || resolved.port?.path === p.path) write(p.stem, p.path, p.bytes, held.get(p.path));
  // what an updated module needs, then every other service of the card that the library has: older or newer, it must fit the package
  const wanted = [...resolved.order, ...deps.services.filter((s) => held.has(servicePath(s.stem)))];
  for (const s of wanted) write(s.stem, servicePath(s.stem), s.bytes, held.get(servicePath(s.stem)));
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
