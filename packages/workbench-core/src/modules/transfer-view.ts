// The merged Transfer list: the library, the card and what is loaded, with the services each row needs and the fit warnings.
import { holdersText, type Held } from './holders.ts';
import {
  RUNTIME_SERVICE_NAMES,
  moduleStateText,
  needsRestart,
  readRuntimeWord,
  type ModuleState,
  type ModuleStateName,
  type PoolEntry,
  type DkEntry,
} from '@digi/dk-session';
import { type Group } from './module-path.ts';
import { type HeaderReader } from './header-reader.ts';
import { fitsNow, type Needs } from './fit.ts';
import { poolTitle } from './fit-pools.ts';
import {
  PORT_NAME,
  nameHash,
  readNeeds,
  serviceFileOf,
  type Need,
  type ServiceFile,
  type ServiceRef,
} from './services.ts';
import { checkCardFile, serviceRefusalOf, type Compatibility } from '../library/compatibility.ts';
import type { TransferRow, CardServiceRef, TransferView, LibraryModule } from './transfer-types.ts';
import { headerInfo, isBuilt } from './library-module.ts';
import { cardHeader, matchCard } from '../card/match.ts';
import { cardFile, tableHead, wholeHead, type CardFile, type CardRead } from '../card/contents.ts';
import { isStale } from './stale-modules.ts';
import { loadsName } from './loads-name.ts';
import { SERVICE_EXT, servicePath, PORT_EXT, isProvider, leafName } from '../card/paths.ts';

export const GROUP_ORDER: Group[] = ['Machines', 'Effects', 'Filters', 'LFO shapes', 'Tools', 'Services'];

/** The place of a group in the list; an unknown type comes last. */
const groupRank = (group: Group | null): number => (group === null ? GROUP_ORDER.length : GROUP_ORDER.indexOf(group));

/**
 * What would not fit on the target (CAPACITY): `[]` when it fits next to what is loaded now (the fit rule, fit.ts), else one line that says what is
 * short and whether the module fits the device when the loaded ones are left out (the next boot loads the selection into an empty runtime).
 * Only a warning: the device refuses a load that does not fit.
 */
export function fitWarnings(row: { loaded: boolean; needs?: Needs }, cap: readonly PoolEntry[] | null): string[] {
  if (!cap || row.loaded || !row.needs) return [];
  const now = fitsNow(row.needs, cap);
  if (!now) return [];
  if (now.notOffered || now.unchecked) return [now.describe_by];
  const alone = fitsNow(row.needs, cap, true) === null;
  return [
    `${now.describe_by}${alone ? '; fits when the modules loaded now are not selected' : '; more than this device has'}`,
  ];
}

/** What the list shows of services: the workbench's `.dks` files, and the facts read from the card files. */
export interface ServiceView {
  services: { file: ServiceFile; needs?: Needs | null }[];
  /** The needs of each `.dkm` and `.dks` on the card, by path. */
  card: { path: string; needs: Need[] }[];
  /** The provided service name hash of each `.dks` on the card, by path. */
  provides: Record<string, number>;
  /** The firmware identity (FW item) of each `.dkport` on the card, by path, and the firmware the device runs (null when it reports none). */
  portFw?: Record<string, string>;
  deviceFw?: string | null;
  runtimeServices?: ReadonlySet<number>;
}

/** A port file on the card whose FW item is not the firmware the device runs: allowed side by side, but no provider of the current need. */
const isForOtherFirmware = (sv: ServiceView, path: string): boolean =>
  path.endsWith(PORT_EXT) && sv.portFw?.[path] !== undefined && sv.portFw[path] !== sv.deviceFw;

/** The other files on the card that hard-need the service in the `.dks` file at `path`. */
function neededBy(sv: ServiceView, path: string): string[] {
  const hash = sv.provides[path];
  return sv.card.filter((c) => c.path !== path && c.needs.some((n) => n.hard && n.hash32 === hash)).map((c) => c.path);
}

/** The services a module needs (hard needs, and the hard needs of those services), dependencies first, among the workbench's files. */
function serviceRefs(
  reader: HeaderReader,
  m: LibraryModule,
  sv: ServiceView,
  card: ReadonlyMap<string, CardFile>,
): ServiceRef[] {
  const byHash = new Map(sv.services.map((x) => [x.file.hash32, x]));
  const out: ServiceRef[] = [];
  const seen = new Set<number>();
  const visit = (needs: Need[]): void => {
    for (const n of needs) {
      const x = n.hard ? byHash.get(n.hash32) : undefined;
      if (!x || seen.has(n.hash32)) continue;
      seen.add(n.hash32);
      visit(x.file.needs);
      const there = card.get(servicePath(x.file.stem));
      out.push({
        stem: x.file.stem,
        label: x.file.label,
        version: x.file.version,
        state: !there
          ? 'not on device'
          : there.state === 'damaged'
            ? 'damaged'
            : there.size === x.file.file_size && there.hash === x.file.hash
              ? 'on device'
              : 'differs',
        size: x.file.file_size,
        ...(x.needs ? { needs: x.needs } : {}),
      });
    }
  };
  if (isBuilt(m)) visit(readNeeds(reader, m.bytes));
  return out;
}

/** Resolve a card module's needs against the card index. Library files only supply labels for missing services. */
function cardServiceRefs(
  needs: Need[],
  needsByPath: Map<string, Need[]>,
  providers: ReadonlyMap<number, Extract<CardServiceRef, { state: 'on device' }>>,
  library: Map<number, string>,
  runtime: ReadonlySet<number>,
  /** The service files of the card that are damaged or not read, by the name hash of their service. */
  broken: ReadonlyMap<number, CardFile>,
): CardServiceRef[] {
  const out: CardServiceRef[] = [];
  const seen = new Set([nameHash(PORT_NAME), ...runtime]);
  const visit = (ns: Need[]) => {
    for (const n of ns) {
      if (!n.hard || n.kind === 'firmware module' || seen.has(n.hash32)) continue;
      seen.add(n.hash32);
      const file = providers.get(n.hash32);
      const there = broken.get(n.hash32);
      // not read yet: nothing is said of this service
      if (!file && there?.state === 'unread') continue;
      const path = file?.path ?? there?.path;
      if (path) visit(needsByPath.get(path) ?? []);
      const label = library.get(n.hash32);
      if (file) out.push(file);
      else if (there)
        out.push({ label: label ?? `${leafName(there.path)} service`, state: 'damaged', path: there.path });
      else out.push({ label: label ?? `Service 0x${n.hash32.toString(16).padStart(8, '0')}`, state: 'not on device' });
    }
  };
  visit(needs);
  return out;
}

const cardWarnings = (c: Compatibility): { warnings?: string[] } =>
  c.kind === 'refused' ? { warnings: c.reasons.flatMap((r) => ('text' in r ? [r.text] : [])) } : {};

/** The list from its parts: the library, the card's LIST, the names MODULES reports loaded, CAPACITY (or null), and what was read of the card files.
 * With `sv` the library and card copies each list their services, and provider rows say which files need them. */
export function mergeView(
  reader: HeaderReader,
  library: LibraryModule[],
  card: DkEntry[],
  loaded: string[],
  cap: readonly PoolEntry[] | null,
  headers: Record<string, CardRead>,
  states: ModuleState[] = [],
  sv?: ServiceView,
  /** The runtime word of the device (INFO): with a card header it makes the text of an E_CONTRACT refusal name both versions. */
  deviceRuntime?: number,
  /** What the loaded modules claim (`loadedClaims`), for the text of a refusal for a full pool. */
  held: readonly Held[] = [],
  /** The module files installed since the boot of `states`: what it said of them is about the files before. */
  installed: ReadonlySet<string> = new Set(),
): Pick<TransferView, 'modules' | 'card_only'> {
  const files = new Map(card.map((c) => [c.path, cardFile(reader, c, headers[c.path])]));
  /** The bytes of each card file that is all there: only of those is compatibility judged. */
  const heads = new Map([...files].map(([path, file]) => [path, wholeHead(file)]));
  /** What the header of a file says it is, also of a damaged one. */
  const identity = (path: string) => headerInfo(reader, tableHead(files.get(path)!) ?? new Uint8Array(0));
  const isDamaged = (path: string): boolean => files.get(path)!.state === 'damaged';
  /** The refusal or load failure of the file at `path` (the runtime keeps the file name, 27 characters at most). */
  const whyNot = (
    path: string,
    isLoaded: boolean,
  ): { not_loaded?: string; load_state?: ModuleStateName; built_runtime?: number } => {
    const base = loadsName(path);
    const found = states.find((x) => x.name === base);
    // a module held until a restart is still listed as loaded
    // a module held until a restart needs one whatever is on the card now
    const untilRestart = found !== undefined && needsRestart(found);
    const f = (isLoaded || installed.has(path)) && !untilRestart ? undefined : found;
    const head = heads.get(path);
    const built = head && readRuntimeWord(head);
    const words = deviceRuntime !== undefined && built ? { built: built.version, device: deviceRuntime } : undefined;
    const text = f && moduleStateText(f, words, poolTitle, (owner, pool) => holdersText(held, owner, pool, cap));
    return f && text
      ? {
          not_loaded: text,
          load_state: f.state,
          ...(built ? { built_runtime: built.version } : {}),
        }
      : {};
  };
  /** The `other_runtime` of the module file at `path`; `note` is its `whyNot`, the verdict of the last boot (none for a file installed since). That
   * verdict counts also when the header passes: the header says nothing of the services the file was built against (E_SVC_ABI). */
  const otherRuntime = (path: string, note: { not_loaded?: string }): { other_runtime?: string } => {
    if (!path.endsWith('.dkm')) return {};
    const verdict = states.some((x) => x.name === loadsName(path) && isStale(x)) ? note.not_loaded : undefined;
    const head = heads.get(path);
    const header =
      head && headerInfo(reader, head)
        ? cardWarnings(checkCardFile(reader, head, deviceRuntime)).warnings?.[0]
        : undefined;
    const text = verdict ?? header;
    return text === undefined ? {} : { other_runtime: text };
  };
  const onCard = new Map(card.map((c) => [c.path, c]));
  const needsByPath = new Map(sv?.card.map((file) => [file.path, file.needs]));
  const providers = new Map<number, Extract<CardServiceRef, { state: 'on device' }>>();
  for (const c of card) {
    if (!c.path.endsWith(SERVICE_EXT)) continue;
    const bytes = heads.get(c.path);
    const stem = leafName(c.path);
    if (!stem || c.path !== servicePath(stem)) continue;
    const service = bytes && serviceFileOf(reader, stem, bytes, c.hash);
    if (!service || service.hash32 !== nameHash(stem) || providers.has(service.hash32)) continue;
    providers.set(service.hash32, {
      label: service.label,
      state: 'on device',
      path: c.path,
      version: service.version,
      size: c.size,
    });
  }
  const libraryLabels = new Map(sv?.services.map(({ file }) => [file.hash32, file.label]));
  const runtime = new Set([...RUNTIME_SERVICE_NAMES.map(nameHash), ...(sv?.runtimeServices ?? [])]);
  // a service file is named after its service, so also a file that cannot be read says which service it is
  const broken = new Map<number, CardFile>();
  for (const file of files.values()) {
    const stem = leafName(file.path);
    if ((file.state === 'damaged' || file.state === 'unread') && file.path === servicePath(stem))
      broken.set(nameHash(stem), file);
  }
  const cardServices = (path: string) => {
    const needs = path.endsWith('.dkm') ? needsByPath.get(path) : undefined;
    if (!needs?.length) return {};
    const refs = cardServiceRefs(needs, needsByPath, providers, libraryLabels, runtime, broken);
    return refs.length ? { card_services: refs } : {};
  };
  const matches = matchCard(
    card.filter((c) => c.path.endsWith('.dkm')).map((c) => ({ path: c.path, header: cardHeader(files.get(c.path)!) })),
    library,
  );
  /** The card path of each library module that the card holds, by id. */
  const found = new Map<string, string>();
  for (const [path, match] of matches) if (match.kind === 'module') found.set(match.module.id, path);
  const modules: TransferRow[] = library.map((m) => {
    const cardPath = found.get(m.id);
    const have = cardPath === undefined ? undefined : onCard.get(cardPath);
    const note = have ? whyNot(have.path, loaded.includes(m.name)) : {};
    const header = have && heads.get(have.path);
    const cardVersion = header ? headerInfo(reader, header)?.version : undefined;
    const damaged = !!have && isDamaged(have.path);
    const row: TransferRow = {
      id: m.id,
      ...(have ? { card_path: have.path } : {}),
      target_path: m.path,
      ...(m.entry ? { entry: m.entry } : {}),
      name: m.name,
      label: m.label,
      group: m.group,
      test: m.test,
      version: m.version,
      file_size: m.file_size,
      ...(have ? { card_size: have.size } : {}),
      arena: m.needs?.ARENA,
      dsp: m.needs?.DSP_AREA,
      needs: m.needs ?? undefined,
      // a damaged file is not the library's build, whatever LIST says of it
      on_card: !have
        ? 'no'
        : !damaged && (m.group === null || m.uncompiled || (have.size === m.file_size && have.hash === m.hash))
          ? 'yes'
          : 'other version',
      ...(damaged ? { damaged } : {}),
      loaded: loaded.includes(m.name),
      ...note,
      ...(have ? otherRuntime(have.path, note) : {}),
      ...(cardVersion && cardVersion.localeCompare(m.version, undefined, { numeric: true }) > 0
        ? { card_newer: true }
        : {}),
      ...(have && isBuilt(m) && checkCardFile(reader, m.bytes, deviceRuntime).kind === 'refused'
        ? { library_old: true }
        : {}),
      ...(have ? cardServices(have.path) : {}),
      ...(m.uncompiled?.requires.length ? { platform_requires: m.uncompiled.requires } : {}),
    };
    const refusal = serviceRefusalOf(m.compatibility);
    if (refusal) row.service_refusal = refusal;
    row.warnings = [...(m.path_error ? [m.path_error] : []), ...fitWarnings(row, cap)];
    row.fits = cap === null ? null : row.warnings.length === 0;
    if (sv) {
      const refs = serviceRefs(reader, m, sv, files);
      if (refs.length) row.services = refs;
    }
    return row;
  });
  modules.sort(
    (a, b) =>
      groupRank(a.group) - groupRank(b.group) ||
      Number(a.test) - Number(b.test) ||
      (a.id ?? '').localeCompare(b.id ?? ''),
  );
  const card_only: TransferRow[] = [];
  for (const c of card) {
    const match = matches.get(c.path);
    if (match?.kind === 'module') continue;
    const h = identity(c.path);
    // another file is the module, which MODULES reports by name
    const second = match?.kind === 'secondCopy' ? match.module : undefined;
    const isLoaded = !!h && !second && loaded.includes(h.name);
    const note = whyNot(c.path, isLoaded);
    card_only.push({
      id: null,
      card_path: c.path,
      ...(match?.kind === 'notInLibrary' ? { not_in_library: true } : {}),
      ...(second ? { second_copy: second.id, label: second.label } : {}),
      name: h?.name || (heads.get(c.path) ? (c.path.split('/').pop() ?? c.path) : leafName(c.path)),
      group: h?.group ?? null,
      known: h !== null,
      version: h?.version ?? null,
      file_size: c.size,
      test: false,
      on_card: 'yes',
      ...(files.get(c.path)!.state === 'unread' ? { unread: true } : {}),
      ...(isDamaged(c.path) ? { damaged: true } : {}),
      loaded: isLoaded,
      ...note,
      ...cardServices(c.path),
      // a file this runtime refuses: no header table of it, or built for another runtime version
      ...(h && heads.get(c.path) ? cardWarnings(checkCardFile(reader, heads.get(c.path)!, deviceRuntime)) : {}),
      ...(second ? {} : otherRuntime(c.path, note)),
      ...(sv && isForOtherFirmware(sv, c.path)
        ? { for_firmware: sv.portFw![c.path]! }
        : sv && isProvider(c.path) && sv.provides[c.path] !== undefined
          ? { needed_by: neededBy(sv, c.path) }
          : {}),
    });
  }
  return { modules, card_only };
}
