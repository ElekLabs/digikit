// A card and a flashed core for the host tests of the update without a flash. A package is [build, flavour]; a service and a module are one file of a
// few bytes each, with a header that the real card step plans from. A restart boots as the core does (safe_mode.rs): each boot counts, a package
// that stays up clears the count, two bad boots make the next one safe (no modules), four the next one core-only. A stop after a change of the
// card leaves every later call dead.
import { DkError, fileHashHex, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { CAP } from '@digi/dk-session/gen_proto';
import { applyMigration } from '../src/card/placement.ts';
import { updateCardFiles } from '../src/card/update.ts';
import { deviceRuntime } from '../src/modules/device-runtime.ts';
import { ROLE_MODULE, ROLE_SERVICE, type HeaderReader } from '../src/modules/header-reader.ts';
import { libraryModule } from '../src/modules/library-module.ts';
import { nameHash, serviceFileOf } from '../src/modules/services.ts';
import type { Emit } from '../src/modules/transfer-types.ts';
import type { SystemPackage } from '../src/runtime/activate-system-package.ts';
import { SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';

export const SERVICE = 'services/a.dks';
export const MODULE = 'modules/a.dkm';
/** Where a release of digikit can move the module to. */
export const MOVED_MODULE = 'modules/tool/a.dkm';
/** Where the module is now. */
export const moduleAt = (card: ReadonlyMap<string, unknown>) => (card.has(MOVED_MODULE) ? MOVED_MODULE : MODULE);

/**
 * The builds. O and H are packages that another Workbench brings; H is older and reports no hash. P differs from the others only in the package:
 * an update to it changes no card file.
 */
export const BUILD = { A: 1, B: 2, C: 3, O: 4, H: 5, P: 6 } as const;
export type Build = (typeof BUILD)[keyof typeof BUILD];
export const FLAVOUR = { good: 0, noStart: 1, hangs: 2, refuses: 3 } as const;
export type Flavour = (typeof FLAVOUR)[keyof typeof FLAVOUR];

export const packageOf = (build: Build, flavour: Flavour = FLAVOUR.good) => Uint8Array.of(build, flavour);
export const serviceOf = (build: Build) => Uint8Array.of(10 + build);
export const moduleOf = (build: Build) => Uint8Array.of(20 + build);
/** An older or a newer build of digikit's module that the user installs: the card step replaces the older one and leaves the newer. */
export const userModule = (n: number, newer: boolean) => Uint8Array.of(newer ? 90 : 80, n);

const VERSION = { older: 0x50, library: 0x100, newer: 0x900 };
/** What the header of a card file says: a service (10..19) or a build of the one module. */
const versionOf = (bytes: Uint8Array): number =>
  bytes[0] === 80 ? VERSION.older : bytes[0] === 90 ? VERSION.newer : VERSION.library;
export const reader = {
  header: (bytes: Uint8Array) => {
    const kind = bytes[0]!;
    const service = kind < 20;
    return {
      size: bytes.length,
      role: service ? ROLE_SERVICE : ROLE_MODULE,
      name: service ? 'a' : 'digikit/a',
      version: versionOf(bytes),
      runtime: 0,
      abi: 0,
      group: 'Tools',
      table: { needs: [], platformNeeds: [], groups: [], provides: service ? [[nameHash('a'), VERSION.library]] : [] },
    };
  },
} as unknown as HeaderReader;

const failed = (status: 'E_NOFILE' | 'E_PROTO' | 'E_PATH' | 'E_WRITE' | 'E_BUSY' | 'E_FULL', error: string) =>
  new DkError({ error, kind: 'device', status });

export interface DeviceState {
  card: Map<string, Uint8Array>;
  /** The folders with nothing in them: entries of the store, as LIST gives them. */
  folders: Set<string>;
  running: Uint8Array;
  started: boolean;
  /** Boots counted that did not stay up (the selection record's boot counter). */
  counter: number;
  safe: boolean;
  hung: boolean;
  free: number;
  /** The name of the flashed core: a flash changes it. */
  core: string;
  /** The builds that are too old to say the hash of their file. */
  hashless: ReadonlySet<number>;
  /** The card files of the last boot that stayed up. */
  ran: { service?: Uint8Array; module?: Uint8Array };
}

const fresh = (): DeviceState => ({
  card: new Map([
    [SYSTEM_PACKAGE_PATH, packageOf(BUILD.A)],
    [SERVICE, serviceOf(BUILD.A)],
    [MODULE, moduleOf(BUILD.A)],
  ]),
  folders: new Set(),
  running: packageOf(BUILD.A),
  started: true,
  counter: 0,
  safe: false,
  hung: false,
  free: 1_000_000,
  core: 'core',
  hashless: new Set([BUILD.H]),
  ran: { service: serviceOf(BUILD.A), module: moduleOf(BUILD.A) },
});

/** Card files are never changed in place, so each is hashed once. */
const hashes = new WeakMap<Uint8Array, string>();
export function hashOf(bytes: Uint8Array): string {
  let hash = hashes.get(bytes);
  if (!hash) hashes.set(bytes, (hash = fileHashHex(bytes)));
  return hash;
}

/** A device on build A. `hashlessA`: A is a package of today, which reports no hash. */
export function newDevice({ hashlessA = false } = {}) {
  return fakeDevice({ ...fresh(), ...(hashlessA && { hashless: new Set([BUILD.A, BUILD.H]) }) });
}

export function fakeDevice(state: DeviceState = fresh()) {
  const { card } = state;
  const steps: string[] = [];
  const stuck = new Set<string>();
  /** Every package that has started on this device. */
  const ran = new Set<string>([hashOf(state.running)]);
  /** Called when the last copy of a content leaves the card. */
  let lost: (hash: string, path: string, by: 'put' | 'delete') => void = () => {};
  let stopAt = 0;
  let busyAt = 0;
  let count = 0;
  let dead = false;
  let hit = false;
  let now = 0;

  const alive = () => {
    if (dead) throw new Error('stopped');
    if (state.hung) throw new DkError({ error: 'no answer', kind: 'timeout' });
  };
  const at = (path: string) => {
    const bytes = card.get(path);
    if (!bytes) throw failed('E_NOFILE', `${path}: no file`);
    return bytes;
  };
  const { folders } = state;
  /** A move never makes a folder go: the one it empties gets its own entry, and a file in a folder drops it. */
  const moved = (from: string, to: string) => {
    for (const folder of folders) if (to.startsWith(`${folder}/`)) folders.delete(folder);
    const parent = from.slice(0, from.lastIndexOf('/'));
    if (![...card.keys(), ...folders].some((p) => p.startsWith(`${parent}/`))) folders.add(parent);
  };
  const step = (name: string, run: () => void) => {
    alive();
    count++;
    if (count === busyAt) {
      hit = true;
      throw failed('E_BUSY', 'busy');
    }
    steps.push(name);
    run();
    // the step is done, then the link is gone
    if (count === stopAt) {
      dead = true;
      hit = true;
      throw new Error('stopped');
    }
  };
  const gone = (path: string, bytes: Uint8Array | undefined, by: 'put' | 'delete') => {
    if (!bytes) return;
    const hash = hashOf(bytes);
    if (![...card.values()].some((b) => hashOf(b) === hash)) lost(hash, path, by);
  };
  const restart = () => {
    const file = card.get(SYSTEM_PACKAGE_PATH);
    state.hung = false;
    state.safe = false;
    // no package file, or too many bad boots: core-only
    state.started = !!file && state.counter < BOOT_LEVEL.CORE_ONLY_AFTER;
    if (!file || !state.started) return;
    state.safe = state.counter >= BOOT_LEVEL.SAFE_AFTER;
    state.counter++;
    state.running = file;
    state.hung = file[1] === FLAVOUR.hangs;
    state.started = !state.hung && file[1] !== FLAVOUR.noStart;
    if (!state.started) return;
    // it stays up, so the count is cleared
    state.counter = 0;
    ran.add(hashOf(file));
    // a safe boot starts the package without modules
    state.ran = state.safe ? {} : { service: card.get(SERVICE), module: card.get(moduleAt(card)) };
  };
  const supported = () => {
    alive();
    if (!state.started) throw failed('E_PROTO', 'no package');
  };
  const info = async () => {
    alive();
    return {
      port: 'dt2',
      runtime: 0x1507,
      core_name: state.core,
      image_id: 'image',
      caps: (1 << CAP.MODULES) | (1 << CAP.LOADS) | (1 << CAP.VERIFY) | (1 << CAP.RENAME),
      safe_mode: !state.started || state.safe,
      // what the running package says of itself: build A has ABI 2, any other ABI 5
      ...(state.started && {
        package: {
          runtime: 0x1507,
          svcAbi: state.running[0] === BUILD.A ? 2 : 5,
          ...(!state.hashless.has(state.running[0]!) && { fileHash: hashOf(state.running) }),
        },
      }),
      free_bytes: state.free,
      card_read_only: false,
      upload_open: false,
    } as unknown as DkInfoFull;
  };
  /** Whether the running package has loaded the selected module and its service. */
  const loads = () =>
    state.started &&
    !state.safe &&
    state.running[1] !== FLAVOUR.refuses &&
    card.has(SERVICE) &&
    card.has(moduleAt(card));
  const session = {
    clock: { now: async () => now, pause: async (ms: number) => void (now += ms) },
    info,
    probe: async <T>(read: (q: unknown) => Promise<T>) => read(true),
    modules: async () => {
      supported();
      return [];
    },
    // what the last boot that stayed up took from the card
    loaded: async () => {
      supported();
      const service = state.ran.service;
      return {
        modules: state.ran.module ? [{ name: 'digikit/a', version: versionOf(state.ran.module) }] : [],
        services: service ? [{ name: 'a', hash: hashOf(service).slice(0, 8) }] : [],
      };
    },
    loadStates: async () => {
      supported();
      return [{ name: 'a.dkm', result: loads() ? 0 : state.safe ? -44 : -73, detail: [0, 0] }];
    },
    list: async (prefix = '') => {
      alive();
      return [
        ...[...card].map(([path, b]) => ({ path, size: b.length, hash: hashOf(b) })),
        ...[...folders].map((path) => ({ path, size: 0, hash: '0'.repeat(64) })),
      ].filter((e) => e.path.startsWith(prefix));
    },
    read: async (path: string, from: number, len: number) => {
      alive();
      return { size: at(path).length, bytes: at(path).slice(from, from + len) };
    },
    header: async (path: string) => {
      alive();
      return at(path).slice();
    },
    verify: async (path: string) => {
      alive();
      return hashOf(at(path));
    },
    put: async (path: string, bytes: Uint8Array) =>
      step(`put ${path}`, () => {
        if (bytes.length > state.free) throw failed('E_FULL', 'the card is full');
        const before = card.get(path);
        card.set(path, bytes.slice());
        if (path === SYSTEM_PACKAGE_PATH) state.counter = 0;
        for (const folder of folders) if (path.startsWith(`${folder}/`)) folders.delete(folder);
        gone(path, before, 'put');
      }),
    delete: async (path: string) =>
      step(`delete ${path}`, () => {
        if (folders.delete(path)) return;
        const before = at(path);
        card.delete(path);
        gone(path, before, 'delete');
      }),
    rename: async (from: string, to: string) => {
      if (stuck.has(from)) throw failed('E_WRITE', 'write failed');
      step(`rename ${from} ${to}`, () => {
        if (card.has(to) || folders.has(to)) throw failed('E_PATH', `${to}: taken`);
        card.set(to, at(from));
        card.delete(from);
        moved(from, to);
      });
    },
    // a stop can fall on these two as well: the request arrives and the link is gone
    retry: async () => step('retry', () => void (state.counter = 0)),
    restart: async () => step('restart', restart),
    waitForBoot: async () => alive(),
  } as unknown as DkSession;
  /** Stop after the n-th change of the card from now (0: never). */
  const stopAfter = (n: number) => {
    steps.length = 0;
    count = 0;
    stopAt = n;
    busyAt = 0;
    dead = false;
    hit = false;
  };
  return {
    session,
    state,
    card,
    steps,
    stuck,
    ran,
    loads,
    restart,
    stopAfter,
    /** The changes of the card and the requests to the core since `stopAfter`, and whether its stop or busy answer has happened. */
    changes: () => ({ made: count, hit }),
    /** The n-th change of the card from now is answered with busy and does nothing. */
    busyAt(n: number) {
      stopAfter(0);
      busyAt = n;
    },
    /** Off and on again: the counter stays. */
    powerCycle() {
      stopAfter(0);
      restart();
    },
    onLost(run: (hash: string, path: string, by: 'put' | 'delete') => void) {
      lost = run;
    },
    running: () => (state.started ? state.running : undefined),
    clone() {
      const copy = fakeDevice({ ...state, card: new Map(card), folders: new Set(folders) });
      for (const hash of ran) copy.ran.add(hash);
      return copy;
    },
  };
}
export type Device = ReturnType<typeof fakeDevice>;

export const brought = (bytes: Uint8Array = packageOf(BUILD.B), plan?: SystemPackage['plan']): SystemPackage => ({
  runtime: 0x1600,
  bytes,
  plan:
    plan ??
    (async ({ moduleSupport, verifiedPackageOnCard, repair }) => {
      if (moduleSupport && verifiedPackageOnCard) return [];
      if (repair && verifiedPackageOnCard) return ['retry', 'restart', 'confirm_support'];
      return ['put', 'verify', 'restart', ...(moduleSupport ? (['wait_for_boot'] as const) : []), 'confirm_support'];
    }),
});

/** A release that has the module at another place: the move that the card step and Install do (`applyMigration`). */
export async function moveModule({ session, card }: Device): Promise<boolean> {
  const bytes = card.get(MODULE);
  if (!bytes || card.has(MOVED_MODULE)) return false;
  const info = await session.info();
  // READ is what lets a card be migrated; the card steps of this fake go without it
  await applyMigration(
    session,
    { ...info, caps: info.caps! | (1 << CAP.READ) },
    {
      moves: [{ id: 'digikit/a', from: MODULE, to: MOVED_MODULE, duplicate: false, hash: hashOf(bytes) }],
      conflicts: [],
      ids: new Map(),
      paths: [],
      selection: null,
    },
  );
  return true;
}

/** The card step of an update to `build`: the real `updateCardFiles`, with the library that goes with that package. */
export const cardStep =
  (dev: Device, pkg: Pick<SystemPackage, 'runtime' | 'bytes'>) =>
  async (replacing?: (paths: string[]) => Promise<void>, emit?: Emit) => {
    const build = pkg.bytes[0] as Build;
    const bytes = serviceOf(build);
    const empty = build === BUILD.P;
    return updateCardFiles({
      session: dev.session,
      reader,
      load: async () => ({
        library: empty ? [] : [(await libraryModule(reader, moduleOf(build)))!],
        failed: [],
        deps: {
          services: empty ? [] : [serviceFileOf(reader, 'a', bytes, hashOf(bytes))!],
          ports: [],
          runtimeServices: new Set<number>(),
          runtimeIdentity: deviceRuntime,
        },
      }),
      brought: replacing && pkg,
      replacing,
      emit,
    });
  };
