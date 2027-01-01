// What the device behind a session holds, as SysEx alone gives it: the store's LIST, the loaded modules, CAPACITY and the header bytes of the card
// files. Nothing here needs the library or patchkit.wasm: the bytes are decoded in the view (build-view.ts).
import { DkError, DkSession, fmtVersion, hasCap } from '@digi/dk-session';
import type { DkEntry, DkInfoFull, DkModule, ModuleState, PoolEntry } from '@digi/dk-session';
import { systemPackageReads } from '../runtime/system-package.ts';
import { isCancelled } from './backend.ts';
import { requireRuntime } from '../card/apply.ts';
import { listModules, listServices, listPorts } from '../card/paths.ts';
import { readCardHead } from '../card/read.ts';
import type { CardRead } from '../card/contents.ts';

export interface DeviceListing {
  info: DkInfoFull;
  /** The LIST of the whole store (the usage is cut from it). */
  everything: DkEntry[];
  /** The module, service and port files of the store. */
  card: DkEntry[];
  loaded: string[];
  /** The version of each loaded module, by name. */
  versions?: Record<string, string>;
  /** CAPACITY as the device gave it (null: none, or not asked yet). */
  capacity: readonly PoolEntry[] | null;
  states: ModuleState[];
  /** The module files installed since the boot that `states` is of (`installed-since-boot.ts`). */
  installed?: ReadonlySet<string>;
  coreOnly: boolean;
  /** What was read of the card files, by path; absent: not read (yet). `card/contents.ts` says what a file is by it. */
  headers: Record<string, CardRead>;
  /** Why a header was not read (no answer, or busy): the rows stand, the facts of the unread files stay unknown. */
  error?: Error;
}

export async function readLoadedModules(
  s: DkSession,
  info: DkInfoFull,
  pkg = systemPackageReads(info),
): Promise<DkModule[]> {
  const modules = (await pkg.command('MODULES', () => s.modules())) ?? [];
  if (hasCap(info, 'MODULE_UI')) return modules;
  return modules.map(({ uiInstance: _reserved, ...module }) => module);
}

export interface DeviceReadOptions {
  /** The target the session belongs to: the kept headers are dropped when it changes. */
  target?: unknown;
  /** False once the result is no longer wanted (the target changed). */
  current?: () => boolean;
  info?: DkInfoFull;
  readLoaded?: typeof readLoadedModules;
  /** Called with the listing as it grows. */
  show?: (listing: DeviceListing) => void;
}

/** A header is kept only when LIST names the content of its file. */
const headerKey = (e: DkEntry): string | undefined =>
  e.hash && !/^0+$/.test(e.hash) ? `${e.path}\0${e.size}\0${e.hash}` : undefined;

/** The read in progress: who is shown its growth, and whether its header reads may be ended. */
interface Reading {
  target: unknown;
  shows: Set<(listing: DeviceListing) => void>;
  cut: boolean;
  joined: boolean;
}

/** The reader of one app's device listings. It keeps the headers it has read for the current target, shares the read in progress, and holds
 * it back while the card is written. */
export function createDeviceReader(installed?: ReadonlySet<string>) {
  const kept = new Map<string, CardRead>();
  let keptFor: unknown;
  let reading: (Reading & { done: Promise<DeviceListing | undefined> }) | undefined;
  let drops = 0;
  /** Changes of the card so far, and the operations that hold the header reads back now. */
  let writes = 0;
  let writing = 0;
  let header: Promise<unknown> = Promise.resolve();
  const waiting: (() => void)[] = [];
  const wake = (): void => {
    for (const go of waiting.splice(0)) go();
  };

  const hold = async <T>(operation: () => Promise<T>): Promise<T> => {
    writing++;
    try {
      await header;
      return await operation();
    } finally {
      if (--writing === 0) wake();
    }
  };

  /** One LIST and what follows from it; `interrupted` ends the header reads, and nothing is shown once the read is not `valid`. */
  async function pass(
    s: DkSession,
    info: DkInfoFull,
    options: DeviceReadOptions,
    read: Reading,
    interrupted: () => boolean,
    valid: () => boolean,
  ): Promise<DeviceListing> {
    requireRuntime(info);
    // one LIST of the whole store per read: the folders and the usage are cut from it
    const everything = await s.list();
    const modules = await listModules(s, info, everything);
    const card = [...modules, ...(await listServices(s, info, everything)), ...(await listPorts(s, info, everything))];
    const headers: Record<string, CardRead> = {};
    for (const c of card) {
      const known = kept.get(headerKey(c) ?? '');
      if (known) headers[c.path] = known;
    }
    const listing: DeviceListing = {
      info,
      everything,
      card,
      loaded: [],
      capacity: null,
      states: [],
      installed,
      coreOnly: false,
      headers,
    };
    const show = () => {
      if (!valid()) return;
      for (const to of read.shows) to({ ...listing, headers: { ...headers } });
    };
    show();
    const pkg = systemPackageReads(info);
    const readLoaded = options.readLoaded ?? readLoadedModules;
    const records = await readLoaded(s, info, pkg);
    listing.loaded = records.map((m) => m.name);
    listing.versions = Object.fromEntries(records.map((m) => [m.name, fmtVersion(m.version)]));
    listing.coreOnly = pkg.coreOnly;
    show();
    const capacity = await pkg.command('POOLS', () => s.capacity());
    listing.states = (await pkg.command('LOADS', () => s.loadStates())) ?? [];
    listing.coreOnly = pkg.coreOnly;
    listing.capacity = pkg.coreOnly ? null : (capacity ?? null);
    // If the package disappeared after MODULES, clear the inventory without sending another package command.
    if (pkg.coreOnly && listing.loaded.length > 0) {
      await readLoaded(s, info, pkg);
      listing.loaded = [];
    }
    show();
    if (!hasCap(info, 'READ')) return listing;
    for (const c of card) {
      if (headers[c.path]) continue;
      while (writing > 0 && !read.cut && !interrupted()) await new Promise<void>((go) => waiting.push(go));
      if (read.cut || interrupted()) break;
      const asked = readCardHead(s, c);
      header = asked.catch(() => {});
      let got: CardRead;
      try {
        got = await asked;
      } catch (e) {
        if (isCancelled(e)) throw e;
        listing.error = e as Error;
        show();
        // the device refused (busy): the next file is asked; no answer: the remaining files are not asked
        if (e instanceof DkError && e.kind === 'device') continue;
        break;
      }
      if (!valid()) break;
      headers[c.path] = got;
      const key = headerKey(c);
      if (key && !got.failed) kept.set(key, got);
      show();
    }
    return listing;
  }

  /** Read until no write has come between: a write pauses the read, and the device is then listed again. */
  async function run(s: DkSession, options: DeviceReadOptions, read: Reading): Promise<DeviceListing | undefined> {
    const mine = drops;
    // What every publish and result of this read goes through: its target is still the one, and it was not dropped. An invalid read ends with
    // nothing and no error: a lost connection is the connection's state, not a read failure.
    const valid = () => mine === drops && options.current?.() !== false;
    let info = options.info;
    for (;;) {
      while (writing > 0 && valid()) await new Promise<void>((go) => waiting.push(go));
      if (!valid()) return undefined;
      const seq = writes;
      const interrupted = () => seq !== writes || !valid();
      try {
        const listing = await pass(s, info ?? (await s.info()), options, read, interrupted, valid);
        if (!valid()) return undefined;
        if (seq === writes) return listing;
      } catch (e) {
        if (!valid()) return undefined;
        if (seq === writes) throw e;
      }
      info = undefined;
    }
  }

  /** Follow the read in progress for `target`, if there is one; it is then not ended by `stop`. */
  function join(target: unknown): Promise<DeviceListing | undefined> | undefined {
    if (!reading || reading.target !== target) return undefined;
    reading.cut = false;
    reading.joined = true;
    return reading.done;
  }

  return {
    join,
    /** Is a read for `target` in progress? It publishes what it finds, and lists again after `changed`. */
    reading: (target: unknown): boolean => reading?.target === target,
    /** Read the device; a read in progress for the same target is shared. */
    read(s: DkSession, options: DeviceReadOptions = {}): Promise<DeviceListing | undefined> {
      if (options.show && reading && reading.target === options.target) reading.shows.add(options.show);
      const running = join(options.target);
      if (running) return running;
      if (options.target !== keptFor) {
        kept.clear();
        keptFor = options.target;
      }
      const read: Reading = {
        target: options.target,
        shows: new Set(options.show ? [options.show] : []),
        cut: false,
        joined: false,
      };
      const done: Promise<DeviceListing | undefined> = run(s, options, read).finally(() => {
        if (reading?.done === done) reading = undefined;
      });
      reading = Object.assign(read, { done });
      return done;
    },
    /** End the header reads of a read that nothing else follows: it resolves with what it has. */
    stop(): void {
      if (reading && !reading.joined) reading.cut = true;
      wake();
    },
    /** Run an operation that writes the card. Header reads pause for it, and a read in progress then lists the device again, also when the
     * operation fails. */
    write<T>(operation: () => Promise<T>): Promise<T> {
      writes++;
      return hold(operation);
    },
    /** As `write`, for one of several attempts: header reads wait and go on; `changed` tells once that the device is to be listed again. */
    hold,
    changed(): void {
      writes++;
    },
    /** The device is gone: the read in progress ends with nothing instead of going on. */
    drop(): void {
      drops++;
      reading = undefined;
      wake();
    },
  };
}
