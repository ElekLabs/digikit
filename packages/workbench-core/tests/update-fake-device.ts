// A card and a flashed core for the host tests of the update without a flash. A package is [build, flavour]; the service and the module of a build
// are one byte each. A restart loads the card's package. The crash counter of the core keeps every package out after a failed start, until a RETRY
// or an upload of the package. A power cut after a change of the card leaves every later call dead.
import { DkError, fileHashHex, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { writeCardFiles } from '../src/firmware/card-update.ts';
import type { HeaderReader } from '../src/modules/header-reader.ts';
import type { SystemPackage } from '../src/runtime/activate-system-package.ts';
import { SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';

export const SERVICE = 'services/a.dks';
export const MODULE = 'modules/a.dkm';

/** The builds. O and H are packages that another Workbench brings; H is older and reports no hash. */
export const BUILD = { A: 1, B: 2, C: 3, O: 4, H: 5 } as const;
export type Build = (typeof BUILD)[keyof typeof BUILD];
export const FLAVOUR = { good: 0, noStart: 1, hangs: 2, refuses: 3 } as const;
export type Flavour = (typeof FLAVOUR)[keyof typeof FLAVOUR];

export const packageOf = (build: Build, flavour: Flavour = FLAVOUR.good) => Uint8Array.of(build, flavour);
export const serviceOf = (build: Build) => Uint8Array.of(10 + build);
export const moduleOf = (build: Build) => Uint8Array.of(20 + build);
/** A module of the user. A card step leaves a `newer` one and replaces any other. */
export const userModule = (n: number, newer: boolean) => Uint8Array.of(newer ? 90 : 80, n);

/** Every file here has a header that names its size. */
export const reader = { header: (bytes: Uint8Array) => ({ size: bytes.length }) } as unknown as HeaderReader;

const failed = (status: 'E_NOFILE' | 'E_PROTO' | 'E_PATH' | 'E_WRITE' | 'E_BUSY', error: string) =>
  new DkError({ error, kind: 'device', status });

export interface DeviceState {
  card: Map<string, Uint8Array>;
  /** The folders with nothing in them: entries of the store, as LIST gives them. */
  folders: Set<string>;
  running: Uint8Array;
  started: boolean;
  counterFull: boolean;
  hung: boolean;
  free: number;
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
  counterFull: false,
  hung: false,
  free: 1_000_000,
});

/** Card files are never changed in place, so each is hashed once. */
const hashes = new WeakMap<Uint8Array, string>();
export function hashOf(bytes: Uint8Array): string {
  let hash = hashes.get(bytes);
  if (!hash) hashes.set(bytes, (hash = fileHashHex(bytes)));
  return hash;
}

export function fakeDevice(state: DeviceState = fresh()) {
  const { card } = state;
  const steps: string[] = [];
  const stuck = new Set<string>();
  /** Every package that has started on this device. */
  const ran = new Set<string>([hashOf(state.running)]);
  /** Called when the last copy of a content leaves the card. */
  let lost: (hash: string, path: string) => void = () => {};
  let stopAt = 0;
  let busyAt = 0;
  let count = 0;
  let dead = false;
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
    if (count === busyAt) throw failed('E_BUSY', 'busy');
    steps.push(name);
    run();
    // the step is done, then the link is gone
    if (count === stopAt) {
      dead = true;
      throw new Error('stopped');
    }
  };
  const gone = (path: string, bytes: Uint8Array | undefined) => {
    if (!bytes) return;
    const hash = hashOf(bytes);
    if (![...card.values()].some((b) => hashOf(b) === hash)) lost(hash, path);
  };
  const restart = () => {
    const file = card.get(SYSTEM_PACKAGE_PATH);
    const flavour = file?.[1];
    state.hung = !state.counterFull && flavour === FLAVOUR.hangs;
    state.started = !state.counterFull && !!file && flavour !== FLAVOUR.noStart && flavour !== FLAVOUR.hangs;
    if (file) state.running = file;
    // a package that does not start fills the counter
    state.counterFull ||= !state.started;
    if (state.started) ran.add(hashOf(state.running));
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
      core_name: 'core',
      image_id: 'image',
      caps: (1 << CAP.MODULES) | (1 << CAP.LOADS) | (1 << CAP.VERIFY) | (1 << CAP.RENAME),
      safe_mode: !state.started,
      // what the running package says of itself: build A has ABI 2, any other ABI 5
      ...(state.started &&
        state.running[0] !== BUILD.H && {
          package: {
            runtime: 0x1507,
            svcAbi: state.running[0] === BUILD.A ? 2 : 5,
            fileHash: hashOf(state.running),
          },
        }),
      free_bytes: state.free,
      card_read_only: false,
      upload_open: false,
    } as unknown as DkInfoFull;
  };
  /** Whether the running package has loaded the selected module and its service. */
  const loads = () => state.started && state.running[1] !== FLAVOUR.refuses && card.has(SERVICE) && card.has(MODULE);
  const session = {
    clock: { now: async () => now, pause: async (ms: number) => void (now += ms) },
    info,
    probe: async <T>(read: (q: unknown) => Promise<T>) => read(true),
    modules: async () => {
      supported();
      return [];
    },
    loadStates: async () => {
      supported();
      return [{ name: 'a.dkm', result: loads() ? 0 : -73 }];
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
    verify: async (path: string) => {
      alive();
      return hashOf(at(path));
    },
    put: async (path: string, bytes: Uint8Array) =>
      step(`put ${path}`, () => {
        const before = card.get(path);
        card.set(path, bytes.slice());
        if (path === SYSTEM_PACKAGE_PATH) state.counterFull = false;
        gone(path, before);
      }),
    delete: async (path: string) =>
      step(`delete ${path}`, () => {
        if (folders.delete(path)) return;
        const before = at(path);
        card.delete(path);
        gone(path, before);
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
    retry: async () => {
      alive();
      steps.push('retry');
      state.counterFull = false;
    },
    restart: async () => {
      alive();
      steps.push('restart');
      restart();
    },
    waitForBoot: async () => alive(),
  } as unknown as DkSession;
  /** Stop after the n-th change of the card from now (0: never). */
  const stopAfter = (n: number) => {
    steps.length = 0;
    count = 0;
    stopAt = n;
    busyAt = 0;
    dead = false;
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
    /** The n-th change of the card from now is answered with busy and does nothing. */
    busyAt(n: number) {
      stopAfter(0);
      busyAt = n;
    },
    /** A power cycle: the counter stays, a hung package is started again. */
    powerCycle() {
      stopAfter(0);
      restart();
    },
    onLost(run: (hash: string, path: string) => void) {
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

/** What `updateCardFiles` does: plan from the files on the card, hand over the paths it replaces, then write. */
export const cardStep = (dev: Device, build: Build) => async (replacing: (paths: string[]) => Promise<void>) => {
  const writes = [
    { id: 'service', path: SERVICE, bytes: serviceOf(build) },
    { id: 'module', path: MODULE, bytes: moduleOf(build) },
  ].filter((w) => {
    const held = dev.card.get(w.path);
    return !!held && held[0] !== 90 && hashOf(held) !== hashOf(w.bytes);
  });
  await replacing(writes.map((w) => w.path));
  const written = await writeCardFiles({ session: dev.session, reader, writes });
  return { written, updated: [], notUpdated: [] };
};
