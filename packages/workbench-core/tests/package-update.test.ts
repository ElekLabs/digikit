// The update without a flash and its way back (packages/workbench-core/src/firmware/package-update.ts): the order, and a stop after every write and
// restart. The device is a fake card and a fake runtime: a restart loads the card's package, and a package that starts with BAD does not start.
import { DkError, fileHashHex, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { expect, test } from 'vitest';
import { memoryBlobStore } from '../src/blob-store.ts';
import { writeCardFiles } from '../src/firmware/card-update.ts';
import type { HeaderReader } from '../src/modules/header-reader.ts';
import { createPackageBackup } from '../src/firmware/package-backup.ts';
import { deviceRuntime } from '../src/modules/device-runtime.ts';
import { ensureNeededServices, refreshServices } from '../src/modules/install.ts';
import { nameHash, serviceFileOf } from '../src/modules/services.ts';
import { serviceRefusalText } from '../src/transfer/transfer-core.ts';
import type { TransferEvent } from '../src/modules/transfer-types.ts';
import { packageOffer } from '../src/firmware/package-offer.ts';
import { restorePackage } from '../src/firmware/package-restore.ts';
import { FlashNeededError, PackageNotStartedError, updatePackage } from '../src/firmware/package-update.ts';
import { CardFilesError } from '../src/firmware/provisioner.ts';
import type { SystemPackage } from '../src/runtime/activate-system-package.ts';
import { SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';

const BAD = 0xbb;
const OLD_ABI = 2;
const NEW_ABI = 5;
const SERVICE = 'services/a.dks';
const MODULE = 'modules/a.dkm';
const OLD = { package: Uint8Array.of(1, 1), service: Uint8Array.of(2, 2), module: Uint8Array.of(3, 3) };
const NEW = { package: Uint8Array.of(4, 4, 4), service: Uint8Array.of(5, 5, 5), module: Uint8Array.of(6, 6, 6) };
const SELECTED = ['a.dkm'];

/** A device whose writes and restarts can be stopped: `stopAt` counts them from 1. */
function fakeDevice() {
  const card = new Map([
    [SYSTEM_PACKAGE_PATH, OLD.package],
    [SERVICE, OLD.service],
    [MODULE, OLD.module],
  ]);
  const steps: string[] = [];
  let running = OLD.package;
  let stopAt = 0;
  let now = 0;
  const step = <T>(name: string, run: () => T): T => {
    steps.push(name);
    const out = run();
    // the step is done, then the link is gone
    if (steps.length === stopAt) throw new Error('stopped');
    return out;
  };
  const runs = () => running[0] !== BAD;
  const down = () => new DkError({ error: 'no package', kind: 'device', status: 'E_PROTO' });
  const info = async () =>
    ({
      port: 'dt2',
      runtime: 0x1507,
      core_name: 'core',
      caps: (1 << CAP.MODULES) | (1 << CAP.LOADS) | (1 << CAP.VERIFY),
      safe_mode: !runs(),
      // what the running package says of itself: the old one has ABI 2, any other the new one's
      ...(runs() && { package: { runtime: 0x1507, svcAbi: running[0] === OLD.package[0] ? OLD_ABI : NEW_ABI } }),
      card_read_only: false,
      upload_open: false,
      image_id: 'image',
    }) as unknown as DkInfoFull;
  const session = {
    clock: { now: async () => now, pause: async (ms: number) => void (now += ms) },
    info,
    probe: async <T>(read: (q: unknown) => Promise<T>) => read(true),
    modules: async () => {
      if (!runs()) throw down();
      return [];
    },
    loadStates: async () => SELECTED.map((name) => ({ name, result: 0 })),
    list: async (prefix = '') =>
      [...card].flatMap(([path, b]) =>
        path.startsWith(prefix) ? [{ path, size: b.length, hash: fileHashHex(b) }] : [],
      ),
    read: async (path: string, at: number, len: number) => ({
      size: card.get(path)!.length,
      bytes: card.get(path)!.slice(at, at + len),
    }),
    verify: async (path: string) => fileHashHex(card.get(path)!),
    put: async (path: string, bytes: Uint8Array) => step(`put ${path}`, () => void card.set(path, bytes.slice())),
    restart: async () => step('restart', () => void (running = card.get(SYSTEM_PACKAGE_PATH)!)),
    waitForBoot: async () => {},
  } as unknown as DkSession;
  return {
    session,
    card,
    steps,
    running: () => running,
    stopAfter: (n: number) => {
      steps.length = 0;
      stopAt = n;
    },
  };
}
type Device = ReturnType<typeof fakeDevice>;

const brought = (bytes: Uint8Array, plan?: SystemPackage['plan']): SystemPackage => ({
  runtime: 0x1600,
  bytes,
  plan:
    plan ??
    (async ({ moduleSupport, verifiedPackageOnCard }) =>
      moduleSupport && verifiedPackageOnCard ? [] : ['put', 'verify', 'restart', 'wait_for_boot', 'confirm_support']),
});

const update = (dev: Device, backup: ReturnType<typeof createPackageBackup>, pkg = brought(NEW.package)) =>
  updatePackage({
    session: dev.session,
    pkg,
    backup,
    check: () => {},
    // what `updateCardFiles` does: the paths to keep, then the writes
    updateCardFiles: async (replacing) => {
      const writes = [
        { id: 'service', path: SERVICE, bytes: NEW.service },
        { id: 'module', path: MODULE, bytes: NEW.module },
      ];
      await replacing(
        writes.filter((w) => fileHashHex(dev.card.get(w.path)!) !== fileHashHex(w.bytes)).map((w) => w.path),
      );
      const written = await writeCardFiles({ session: dev.session, reader, writes });
      return { written, updated: [], notUpdated: [] };
    },
  });

const cardOf = (dev: Device) => [dev.card.get(SYSTEM_PACKAGE_PATH), dev.card.get(SERVICE), dev.card.get(MODULE)];
const newCard = [NEW.package, NEW.service, NEW.module];
const oldCard = [OLD.package, OLD.service, OLD.module];
const info = (dev: Device) => dev.session.info();
/** Every file here has a header that names its size, but an empty one. */
const reader = { header: (bytes: Uint8Array) => ({ size: bytes.length }) } as unknown as HeaderReader;

test('the card files first, then the package, one restart, and the copy is gone', async () => {
  const dev = fakeDevice();
  const backup = createPackageBackup(memoryBlobStore());
  const out = await update(dev, backup);
  expect(dev.steps).toEqual([`put ${SERVICE}`, `put ${MODULE}`, `put ${SYSTEM_PACKAGE_PATH}`, 'restart']);
  expect(out).toEqual({ changed: true, lines: ['Card files updated: 2.'] });
  expect(await backup.read(await info(dev))).toBeUndefined();
  expect(await update(dev, backup)).toEqual({ changed: false, lines: [] });
});

test.each([1, 2, 3, 4])('a stop after step %i: the same step again completes the update', async (stop) => {
  const dev = fakeDevice();
  const backup = createPackageBackup(memoryBlobStore());
  dev.stopAfter(stop);
  await expect(update(dev, backup)).rejects.toThrow();
  dev.stopAfter(0);
  await update(dev, backup);
  expect(cardOf(dev)).toEqual(newCard);
  expect(dev.running()).toEqual(NEW.package);
  expect(await backup.read(await info(dev))).toBeUndefined();
});

test.each([1, 2, 3])(
  'a stop after step %i and a repeat: the copy still has the old package and files',
  async (stop) => {
    const dev = fakeDevice();
    const backup = createPackageBackup(memoryBlobStore());
    dev.stopAfter(stop);
    await expect(update(dev, backup)).rejects.toThrow();
    // the repeat stops after its first write as well
    dev.stopAfter(1);
    await expect(update(dev, backup)).rejects.toThrow();
    const copy = await backup.read(await info(dev));
    expect(copy).toEqual({
      package: OLD.package,
      files: [
        { path: SERVICE, bytes: OLD.service },
        { path: MODULE, bytes: OLD.module },
      ],
    });
  },
);

const badPackage = Uint8Array.of(BAD, 4);

test('a package that does not start offers the way back, and the way back puts the old package and files', async () => {
  const dev = fakeDevice();
  const backup = createPackageBackup(memoryBlobStore());
  await expect(update(dev, backup, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  expect(await packageOffer(dev.session, { bytes: badPackage }, backup)).toEqual({ install: true, back: true });
  await restorePackage({ session: dev.session, reader, backup, check: () => {} });
  expect(cardOf(dev)).toEqual(oldCard);
  expect(dev.running()).toEqual(OLD.package);
  expect(await backup.read(await info(dev))).toBeUndefined();
});

test.each([1, 2, 3, 4])('a stop after step %i of the way back: the same step again completes it', async (stop) => {
  const dev = fakeDevice();
  const backup = createPackageBackup(memoryBlobStore());
  await expect(update(dev, backup, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  dev.stopAfter(stop);
  await expect(restorePackage({ session: dev.session, reader, backup, check: () => {} })).rejects.toThrow();
  dev.stopAfter(0);
  await restorePackage({ session: dev.session, reader, backup, check: () => {} });
  expect(cardOf(dev)).toEqual(oldCard);
  expect(dev.running()).toEqual(OLD.package);
});

test('a package that needs a flash changes nothing and gives the reason', async () => {
  const dev = fakeDevice();
  const backup = createPackageBackup(memoryBlobStore());
  const needsFlash = brought(NEW.package, async () => {
    throw new Error('Flash needed. The flashed part on this device cannot run this update.');
  });
  await expect(update(dev, backup, needsFlash)).rejects.toThrow(FlashNeededError);
  expect(dev.steps).toEqual([]);
});

test('a card file failure leaves the old package', async () => {
  const dev = fakeDevice();
  const backup = createPackageBackup(memoryBlobStore());
  dev.stopAfter(1);
  await expect(update(dev, backup)).rejects.toThrow(CardFilesError);
  expect(dev.card.get(SYSTEM_PACKAGE_PATH)).toEqual(OLD.package);
});

test('a copy of another core is not offered', async () => {
  const backup = createPackageBackup(memoryBlobStore());
  await backup.keep({ port: 'dt2', core_name: 'one', runtime: 1 }, OLD.package, []);
  expect(await backup.read({ port: 'dt2', core_name: 'two', runtime: 1 })).toBeUndefined();
});

test('a file of the copy that is empty is not written back', async () => {
  const dev = fakeDevice();
  const backup = createPackageBackup(memoryBlobStore());
  await backup.keep(await info(dev), OLD.package, [{ path: MODULE, bytes: new Uint8Array() }]);
  dev.card.set(SYSTEM_PACKAGE_PATH, badPackage);
  await dev.session.restart();
  await restorePackage({ session: dev.session, reader, backup, check: () => {} });
  expect(dev.card.get(MODULE)).toEqual(OLD.module);
});

/** A service file is [name, abi]; a module file is one that needs the service. */
const headers = {
  header: (bytes: Uint8Array) => ({
    size: bytes.length,
    role: bytes[0] === MODULE_NEEDS[0] ? 0 : 1,
    abi: bytes[1],
    runtime: 0,
    table: {
      needs: bytes[0] === MODULE_NEEDS[0] ? [[nameHash('a'), 0, true]] : [],
      platformNeeds: [],
      provides: [[nameHash('a'), 0x100]],
    },
  }),
} as unknown as HeaderReader;
const MODULE_NEEDS = Uint8Array.of(9, 9);

test('after the way back nothing writes a service that the old package cannot run', async () => {
  const dev = fakeDevice();
  const backup = createPackageBackup(memoryBlobStore());
  await expect(update(dev, backup, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  await restorePackage({ session: dev.session, reader, backup, check: () => {} });
  // the workbench again: its services are built with the new package
  const deps = {
    services: [serviceFileOf(headers, 'a', NEW.service, fileHashHex(NEW.service))!],
    ports: [],
    runtimeServices: new Set<number>(),
    runtimeIdentity: deviceRuntime,
  };
  expect(await refreshServices(dev.session, headers, deps, [])).toEqual([]);
  const events: TransferEvent[] = [];
  dev.card.set(MODULE, MODULE_NEEDS);
  await ensureNeededServices(dev.session, headers, [MODULE], deps, (e) => events.push(e));
  expect(events.flatMap((e) => (e.event === 'refuse' ? [serviceRefusalText(e.refusal)] : []))).toEqual([
    expect.stringContaining('The device needs the update'),
  ]);
  expect(dev.card.get(SERVICE)).toEqual(OLD.service);
  expect(await packageOffer(dev.session, { bytes: NEW.package }, backup)).toEqual({ install: true, back: false });
  await dev.session.restart();
  expect(dev.running()).toEqual(OLD.package);
});
