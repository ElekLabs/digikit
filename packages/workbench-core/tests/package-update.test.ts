// The update without a flash and its way back (packages/workbench-core/src/firmware/package-update.ts, package-restore.ts): the order, and a stop
// after every change of the card and every restart. The device is a fake card and core: a restart loads the card's package, a package that starts
// with BAD does not start, and the core's crash counter keeps every package out until a RETRY or an upload of the package.
import { DkError, fileHashHex, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { describe, expect, test } from 'vitest';
import { writeCardFiles } from '../src/firmware/card-update.ts';
import { packageOffer } from '../src/firmware/package-offer.ts';
import { restorePackage } from '../src/firmware/package-restore.ts';
import { PackageNotStartedError, updatePackage } from '../src/firmware/package-update.ts';
import { deviceRuntime } from '../src/modules/device-runtime.ts';
import type { HeaderReader } from '../src/modules/header-reader.ts';
import { ensureNeededServices, refreshServices } from '../src/modules/install.ts';
import { nameHash, serviceFileOf } from '../src/modules/services.ts';
import type { TransferEvent } from '../src/modules/transfer-types.ts';
import { CardFilesError, FlashNeededError, type SystemPackage } from '../src/runtime/activate-system-package.ts';
import { SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';
import { serviceRefusalText } from '../src/transfer/transfer-core.ts';

const BAD = 0xbb;
const OLD_ABI = 2;
const NEW_ABI = 5;
const SERVICE = 'services/a.dks';
const MODULE = 'modules/a.dkm';
const OLD = { package: Uint8Array.of(1, 1), service: Uint8Array.of(2, 2), module: Uint8Array.of(3, 3) };
const NEW = { package: Uint8Array.of(4, 4, 4), service: Uint8Array.of(5, 5, 5), module: Uint8Array.of(6, 6, 6) };
const SELECTED = ['a.dkm'];

/** A device whose changes and restarts can be stopped: `stopAfter` counts them from 1. */
function fakeDevice() {
  const card = new Map([
    [SYSTEM_PACKAGE_PATH, OLD.package],
    [SERVICE, OLD.service],
    [MODULE, OLD.module],
  ]);
  const steps: string[] = [];
  const stuck = new Set<string>();
  let running = OLD.package;
  let started = true;
  let counterFull = false;
  let free = 1_000_000;
  let stopAt = 0;
  let now = 0;
  const step = (name: string, run: () => void) => {
    steps.push(name);
    run();
    // the step is done, then the link is gone
    if (steps.length === stopAt) throw new Error('stopped');
  };
  const at = (path: string): Uint8Array => {
    const bytes = card.get(path);
    if (!bytes) throw new DkError({ error: `${path}: no file`, kind: 'device', status: 'E_NOFILE' });
    return bytes;
  };
  const restart = () => {
    const file = card.get(SYSTEM_PACKAGE_PATH);
    started = !counterFull && !!file && file[0] !== BAD;
    if (file) running = file;
    // a package that does not start fills the counter
    counterFull ||= !started;
  };
  const down = () => new DkError({ error: 'no package', kind: 'device', status: 'E_PROTO' });
  const info = async () =>
    ({
      port: 'dt2',
      runtime: 0x1507,
      core_name: 'core',
      image_id: 'image',
      caps: (1 << CAP.MODULES) | (1 << CAP.LOADS) | (1 << CAP.VERIFY) | (1 << CAP.RENAME),
      safe_mode: !started,
      // what the running package says of itself: the old one has ABI 2, any other the new one's
      ...(started && {
        package: {
          runtime: 0x1507,
          svcAbi: running[0] === OLD.package[0] ? OLD_ABI : NEW_ABI,
          fileHash: fileHashHex(running),
        },
      }),
      free_bytes: free,
      card_read_only: false,
      upload_open: false,
    }) as unknown as DkInfoFull;
  const session = {
    clock: { now: async () => now, pause: async (ms: number) => void (now += ms) },
    info,
    probe: async <T>(read: (q: unknown) => Promise<T>) => read(true),
    modules: async () => {
      if (!started) throw down();
      return [];
    },
    loadStates: async () => SELECTED.map((name) => ({ name, result: 0 })),
    list: async (prefix = '') =>
      [...card].flatMap(([path, b]) =>
        path.startsWith(prefix) ? [{ path, size: b.length, hash: fileHashHex(b) }] : [],
      ),
    read: async (path: string, from: number, len: number) => ({
      size: at(path).length,
      bytes: at(path).slice(from, from + len),
    }),
    verify: async (path: string) => fileHashHex(at(path)),
    put: async (path: string, bytes: Uint8Array) =>
      step(`put ${path}`, () => {
        card.set(path, bytes.slice());
        if (path === SYSTEM_PACKAGE_PATH) counterFull = false;
      }),
    delete: async (path: string) =>
      step(`delete ${path}`, () => {
        at(path);
        card.delete(path);
      }),
    rename: async (from: string, to: string) => {
      if (stuck.has(from)) throw new DkError({ error: 'write failed', kind: 'device', status: 'E_WRITE' });
      step(`rename ${from} ${to}`, () => {
        if (card.has(to)) throw new DkError({ error: `${to}: taken`, kind: 'device', status: 'E_PATH' });
        card.set(to, at(from));
        card.delete(from);
      });
    },
    retry: async () => step('retry', () => void (counterFull = false)),
    restart: async () => step('restart', restart),
    waitForBoot: async () => {},
  } as unknown as DkSession;
  return {
    session,
    card,
    steps,
    stuck,
    running: () => (started ? running : undefined),
    setFree: (bytes: number) => (free = bytes),
    stopAfter: (n: number) => {
      steps.length = 0;
      stopAt = n;
    },
    restart,
  };
}
type Device = ReturnType<typeof fakeDevice>;

const brought = (bytes: Uint8Array = NEW.package, plan?: SystemPackage['plan']): SystemPackage => ({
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
const update = (dev: Device, pkg = brought()) =>
  updatePackage({
    session: dev.session,
    pkg,
    check: () => {},
    updateCardFiles: async (replacing) => {
      const writes = [
        { id: 'service', path: SERVICE, bytes: NEW.service },
        { id: 'module', path: MODULE, bytes: NEW.module },
      ].filter((w) => dev.card.has(w.path) && fileHashHex(dev.card.get(w.path)!) !== fileHashHex(w.bytes));
      await replacing(writes.map((w) => w.path));
      const written = await writeCardFiles({ session: dev.session, reader, writes });
      return { written, updated: [], notUpdated: [] };
    },
  });
const back = (dev: Device) => restorePackage({ session: dev.session, check: () => {} });
const offer = (dev: Device, bytes = NEW.package) => packageOffer(dev.session, { bytes });

const cardOf = (dev: Device) => [dev.card.get(SYSTEM_PACKAGE_PATH), dev.card.get(SERVICE), dev.card.get(MODULE)];
const newCard = [NEW.package, NEW.service, NEW.module];
const oldCard = [OLD.package, OLD.service, OLD.module];
const leftovers = (dev: Device) => [...dev.card.keys()].filter((p) => p.startsWith('digikit/update'));
/** Every file here has a header that names its size, but an empty one. */
const reader = { header: (bytes: Uint8Array) => ({ size: bytes.length }) } as unknown as HeaderReader;
const badPackage = Uint8Array.of(BAD, 4);

/** How many steps a whole run takes, so that a break can be put after each one. */
async function stepsOf(run: (dev: Device) => Promise<unknown>, before?: (dev: Device) => Promise<unknown>) {
  const dev = fakeDevice();
  await before?.(dev);
  dev.stopAfter(0);
  await run(dev).catch(() => {});
  return dev.steps.length;
}

test('the package beside the live one, the old files kept, the card files, the swap, one restart', async () => {
  const dev = fakeDevice();
  const out = await update(dev);
  expect(dev.steps.map((s) => s.split(' ')[0])).toEqual([
    'put', // the new package, staged
    'put', // the record
    'put', // the record, with the files that are replaced
    'rename', // keep the service
    'rename', // keep the module
    'put',
    'put',
    'rename', // the old package aside
    'rename', // the new one to the live path
    'retry',
    'restart',
    'delete',
    'delete',
    'delete',
    'delete',
  ]);
  expect(out).toEqual({ changed: true, lines: ['Card files updated: 2.', 'System package verified and active.'] });
  expect(cardOf(dev)).toEqual(newCard);
  expect(leftovers(dev)).toEqual([]);
  expect(await update(dev)).toEqual({ changed: false, lines: ['The system package is already active.'] });
});

const STEPS = await stepsOf(update);
const each = (n: number) => Array.from({ length: n }, (_, i) => i + 1);

describe.each(each(STEPS))('an update stopped after step %i', (stop) => {
  const cut = async () => {
    const dev = fakeDevice();
    dev.stopAfter(stop);
    await update(dev).catch(() => {});
    dev.stopAfter(0);
    return dev;
  };
  // the state is all on the card, so this run is the same for the Workbench that stopped and for any other
  test('the same step again completes it', async () => {
    const dev = await cut();
    await update(dev);
    expect(cardOf(dev)).toEqual(newCard);
    expect(dev.running()).toEqual(NEW.package);
    expect(leftovers(dev)).toEqual([]);
  });

  test('after a power cycle the device runs the old package or the new one, or the way back is offered', async () => {
    const dev = await cut();
    dev.restart();
    if (dev.running()) return;
    expect((await offer(dev)).back).toBe(true);
    await back(dev);
    expect(dev.running()).toEqual(OLD.package);
    expect(cardOf(dev)).toEqual(oldCard);
  });
});

test('a new package on the card that does not run yet is not active: it gets its restart', async () => {
  const dev = fakeDevice();
  // another Workbench wrote the package and stopped, with no record
  dev.card.set(SYSTEM_PACKAGE_PATH, NEW.package);
  expect(await offer(dev)).toEqual({ install: 'incomplete', back: false });
  await update(dev);
  expect(dev.running()).toEqual(NEW.package);
});

test('a Workbench that brings the old package removes nothing of an update that is not complete', async () => {
  const dev = fakeDevice();
  // stopped after the old files were kept
  dev.stopAfter(5);
  await expect(update(dev)).rejects.toThrow();
  dev.stopAfter(0);
  expect((await update(dev, brought(OLD.package))).changed).toBe(false);
  await back(dev);
  expect(cardOf(dev)).toEqual(oldCard);
});

test('a later Workbench with another package keeps the first old one', async () => {
  const dev = fakeDevice();
  await expect(update(dev, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  const worse = Uint8Array.of(BAD, 5, 5);
  await expect(update(dev, brought(worse))).rejects.toThrow(PackageNotStartedError);
  await back(dev);
  expect(cardOf(dev)).toEqual(oldCard);
  expect(dev.running()).toEqual(OLD.package);
});

test('a second unit of the same model has its own record: it takes nothing from the first', async () => {
  const [a, b] = [fakeDevice(), fakeDevice()];
  await expect(update(a, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  await update(b);
  expect(await offer(a, badPackage)).toEqual({ install: 'no-support', back: true });
  await back(a);
  expect(cardOf(a)).toEqual(oldCard);
  expect(cardOf(b)).toEqual(newCard);
});

test('the way back: the old package starts although the crash counter is full', async () => {
  const dev = fakeDevice();
  await expect(update(dev, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  expect(await back(dev)).toEqual({ lines: ['The old system package is active again.'] });
  expect(dev.running()).toEqual(OLD.package);
  expect(cardOf(dev)).toEqual(oldCard);
  expect(leftovers(dev)).toEqual([]);
});

const BACK_STEPS = await stepsOf(back, (dev) => update(dev, brought(badPackage)).catch(() => {}));

test.each(each(BACK_STEPS))('a way back stopped after step %i: the same step again completes it', async (stop) => {
  const dev = fakeDevice();
  await expect(update(dev, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  dev.stopAfter(stop);
  await back(dev).catch(() => {});
  dev.stopAfter(0);
  dev.restart();
  // a stop in the cleanup leaves a device that runs and nothing to offer
  if (!dev.running() || (await offer(dev)).back) await back(dev);
  expect(dev.running()).toEqual(OLD.package);
  expect(cardOf(dev)).toEqual(oldCard);
});

test('a card file that cannot be put back does not stop the old package, and can be tried again', async () => {
  const dev = fakeDevice();
  await expect(update(dev, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  dev.stuck.add(SERVICE);
  const out = await back(dev);
  expect(dev.running()).toEqual(OLD.package);
  expect(out.lines[1]).toContain(`Not put back: ${SERVICE}`);
  expect(await offer(dev)).toEqual({ install: 'incomplete', back: true });
  expect(dev.card.get(MODULE)).toEqual(OLD.module);
  dev.stuck.clear();
  await back(dev);
  expect(cardOf(dev)).toEqual(oldCard);
  expect(leftovers(dev)).toEqual([]);
});

test('a package that needs a flash changes nothing, and gives the reason and the image id', async () => {
  const dev = fakeDevice();
  const refusal = brought(NEW.package, async () => {
    throw new FlashNeededError('Flash this release first.');
  });
  expect(await update(dev, refusal)).toEqual({
    changed: false,
    lines: ['Flash this release first.', 'Image id of this device: image.'],
    flashNeeded: 'Flash this release first.',
  });
  expect(dev.steps).toEqual([]);
});

test('a card without the room for both is refused before the first write', async () => {
  const dev = fakeDevice();
  dev.setFree(5);
  await expect(update(dev)).rejects.toThrow('Not enough card space.');
  expect(dev.steps).toEqual([]);
});

test('a card file failure leaves the old package', async () => {
  const dev = fakeDevice();
  dev.stuck.add(SERVICE);
  await expect(update(dev)).rejects.toThrow(CardFilesError);
  expect(dev.card.get(SYSTEM_PACKAGE_PATH)).toEqual(OLD.package);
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

test('after the way back nothing writes a service or a port file that the old package cannot use', async () => {
  const dev = fakeDevice();
  await expect(update(dev, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  await back(dev);
  const port = 'ports/dt2-1.17.dkport';
  dev.card.set(port, Uint8Array.of(1));
  // the workbench again: its services are built with the new package
  const deps = {
    services: [serviceFileOf(headers, 'a', NEW.service, fileHashHex(NEW.service))!],
    ports: [{ stem: 'dt2-1.17', label: 'port', fw: '', path: port, bytes: Uint8Array.of(2), file_size: 1, hash: '' }],
    runtimeServices: new Set<number>(),
    runtimeIdentity: deviceRuntime,
  };
  expect(await refreshServices(dev.session, headers, deps, [])).not.toContain(port);
  const events: TransferEvent[] = [];
  dev.card.set(MODULE, MODULE_NEEDS);
  await ensureNeededServices(dev.session, headers, [MODULE], deps, (e) => events.push(e));
  expect(events.flatMap((e) => (e.event === 'refuse' ? [serviceRefusalText(e.refusal)] : []))).toEqual([
    expect.stringContaining('The device needs the update'),
  ]);
  expect(dev.card.get(SERVICE)).toEqual(OLD.service);
  expect(await offer(dev)).toEqual({ install: 'other', back: false });
});
