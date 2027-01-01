// The update without a flash, its way back and Remove Old Files (packages/workbench-core/src/firmware/package-*.ts): the order, and a stop after
// every change of the card. The device is update-fake-device.ts. update-model.test.ts runs these together in every order.
import { fileHashHex } from '@digi/dk-session';
import { describe, expect, test } from 'vitest';
import { packageOffer } from '../src/firmware/package-offer.ts';
import { removeOldFiles } from '../src/firmware/package-remove.ts';
import { restorePackage } from '../src/firmware/package-restore.ts';
import { PackageNotStartedError, updatePackage } from '../src/firmware/package-update.ts';
import { deviceRuntime } from '../src/modules/device-runtime.ts';
import type { HeaderReader } from '../src/modules/header-reader.ts';
import { updateCardFiles } from '../src/card/update.ts';
import { ensureNeededServices } from '../src/modules/install.ts';
import { nameHash, serviceFileOf } from '../src/modules/services.ts';
import type { TransferEvent } from '../src/modules/transfer-types.ts';
import { CardFilesError, FlashNeededError, type SystemPackage } from '../src/runtime/activate-system-package.ts';
import { SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';
import { serviceRefusalText } from '../src/transfer/transfer-core.ts';
import {
  brought,
  BUILD,
  cardStep,
  fakeDevice,
  FLAVOUR,
  MODULE,
  moduleOf,
  newDevice,
  packageOf,
  SERVICE,
  serviceOf,
  userModule,
  type Device,
} from './update-fake-device.ts';

const OLD = { package: packageOf(BUILD.A), service: serviceOf(BUILD.A), module: moduleOf(BUILD.A) };
const NEW = { package: packageOf(BUILD.B), service: serviceOf(BUILD.B), module: moduleOf(BUILD.B) };

const update = (dev: Device, pkg: SystemPackage = brought()) =>
  updatePackage({
    session: dev.session,
    pkg,
    check: () => {},
    updateCardFiles: cardStep(dev, pkg),
    settleCardFiles: () => cardStep(dev, pkg)(),
  });
const back = (dev: Device) => restorePackage({ session: dev.session, check: () => {} });
/** The way back of a user who has read the warnings. */
const anyway = (dev: Device) => restorePackage({ session: dev.session, check: () => {}, proceed: async () => true });
const remove = (dev: Device) => removeOldFiles({ session: dev.session });
const offer = (dev: Device, bytes = NEW.package) => packageOffer(dev.session, { bytes });

const cardOf = (dev: Device) => [dev.card.get(SYSTEM_PACKAGE_PATH), dev.card.get(SERVICE), dev.card.get(MODULE)];
const newCard = [NEW.package, NEW.service, NEW.module];
const oldCard = [OLD.package, OLD.service, OLD.module];
const leftovers = (dev: Device) => [...dev.card.keys()].filter((p) => p.startsWith('digikit/update'));
const badPackage = packageOf(BUILD.B, FLAVOUR.noStart);
const OLD_FILES = [
  'digikit/update-old/services/a.dks',
  'digikit/update-old/modules/a.dkm',
  'digikit/update-old/system.dksp',
];
/** What a complete update leaves: the record and the three old files. */
const KEPT_FILES = ['digikit/update', ...OLD_FILES].toSorted();
const KEPT = 'The old system package and the old files stay on the card until the next update.';
const complete = { install: undefined, back: true, remove: true, complete: true };

/** How many changes of the card and requests to the core a whole run takes, so that a break can be put after each one. */
async function stepsOf(run: (dev: Device) => Promise<unknown>, before?: (dev: Device) => Promise<unknown>) {
  const dev = fakeDevice();
  await before?.(dev);
  dev.stopAfter(0);
  await run(dev).catch(() => {});
  return dev.steps.length;
}

test('the record, the package beside the live one, the card files with the old ones kept, the swap, one restart', async () => {
  const dev = fakeDevice();
  const out = await update(dev);
  expect(dev.steps.map((s) => s.split(' ')[0])).toEqual([
    'put', // the record
    'put', // the new package, staged
    'put', // the record
    'put', // the record, with the files that are kept
    'rename', // keep the service
    'rename', // keep the module
    'put',
    'put',
    'put', // the record, with what was written
    'rename', // the old package aside
    'rename', // the new one to the live path
    'retry',
    'put', // the record: a restart is asked
    'restart',
    'put', // the record: the update is complete
  ]);
  expect(out).toEqual({
    changed: true,
    lines: ['Card files updated: 2.', KEPT, 'System package verified and active.'],
  });
  expect(cardOf(dev)).toEqual(newCard);
  expect(leftovers(dev).toSorted()).toEqual(KEPT_FILES);
  expect(await offer(dev)).toEqual(complete);
  dev.stopAfter(0);
  expect(await update(dev)).toEqual({ changed: false, lines: ['The system package is already active.', KEPT] });
  expect(dev.steps).toEqual([]);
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
    expect(await offer(dev)).toEqual(complete);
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
  expect(await offer(dev)).toEqual({ install: 'incomplete', back: false, remove: false });
  await update(dev);
  expect(dev.running()).toEqual(NEW.package);
});

test('a Workbench that brings the old package ends an open update at that package', async () => {
  const dev = fakeDevice();
  // stopped after the old files were kept
  dev.stopAfter(6);
  await expect(update(dev)).rejects.toThrow();
  dev.stopAfter(0);
  expect((await update(dev, brought(OLD.package))).changed).toBe(true);
  expect(dev.running()).toEqual(OLD.package);
  expect(cardOf(dev)).toEqual(oldCard);
  expect(leftovers(dev)).toEqual([]);
});

test('a later Workbench with another package keeps the first old one', async () => {
  const dev = fakeDevice();
  await expect(update(dev, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  const worse = packageOf(BUILD.C, FLAVOUR.noStart);
  await expect(update(dev, brought(worse))).rejects.toThrow(PackageNotStartedError);
  await back(dev);
  expect(cardOf(dev)).toEqual(oldCard);
  expect(dev.running()).toEqual(OLD.package);
});

test('a second unit of the same model has its own record: it takes nothing from the first', async () => {
  const [a, b] = [fakeDevice(), fakeDevice()];
  await expect(update(a, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  await update(b);
  expect(await offer(a, badPackage)).toEqual({ install: 'no-support', back: true, remove: false, failed: true });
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
  if (!dev.running() || (await offer(dev)).back) await anyway(dev);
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
  expect(await offer(dev)).toEqual({ install: 'incomplete', back: true, remove: false });
  expect(dev.card.get(MODULE)).toEqual(OLD.module);
  dev.stuck.clear();
  await anyway(dev);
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
  dev.state.free = 4;
  await expect(update(dev)).rejects.toThrow('Not enough card space.');
  expect(dev.steps).toEqual([]);
});

test('a card file failure leaves the old package', async () => {
  const dev = fakeDevice();
  dev.stuck.add(SERVICE);
  await expect(update(dev)).rejects.toThrow(CardFilesError);
  expect(dev.card.get(SYSTEM_PACKAGE_PATH)).toEqual(OLD.package);
});

test('a new package that runs and refuses a service keeps the old files, until the user removes them', async () => {
  const dev = fakeDevice();
  const refusing = packageOf(BUILD.B, FLAVOUR.refuses);
  expect((await update(dev, brought(refusing))).lines).toContain('The old files are still on the card.');
  expect(await offer(dev, refusing)).toEqual({ install: undefined, back: true, remove: true });
  expect(await remove(dev)).toEqual({
    lines: ['The old files are removed. The old system package cannot be put back after this.'],
  });
  expect(leftovers(dev)).toEqual([]);
  expect(await offer(dev, refusing)).toEqual({ install: undefined, back: false, remove: false });
  await expect(remove(dev)).rejects.toThrow('There are no old files to remove.');
});

test('a module that the user installed in the way is saved and named, not deleted', async () => {
  const dev = fakeDevice();
  await expect(update(dev, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  const mine = userModule(1, true);
  dev.card.set(MODULE, mine);
  expect((await back(dev)).warnings).toEqual([
    'Replaced since the update: modules/a.dkm. The old file is put back. The file there now moves to digikit/saved/.',
  ]);
  const out = await anyway(dev);
  expect(out.lines).toContain('Not deleted, now on the card as: digikit/saved/modules/a.dkm.');
  expect(dev.card.get('digikit/saved/modules/a.dkm')).toEqual(mine);
  expect(cardOf(dev)).toEqual(oldCard);
});

test('an update that goes on is not refused for room that its files have already', async () => {
  const dev = fakeDevice();
  dev.stopAfter(6);
  await expect(update(dev)).rejects.toThrow();
  dev.stopAfter(0);
  dev.state.free = 4;
  // the room check of a new update would refuse here; the card itself says it is full
  await expect(update(dev)).rejects.toThrow('the card is full');
});

test('a package of today reports no hash: before the restart nothing is offered that deletes it', async () => {
  const dev = newDevice({ hashlessA: true });
  // the change before the RETRY: the new package is at the live path, the old one still runs
  dev.stopAfter(11);
  await expect(update(dev)).rejects.toThrow();
  dev.stopAfter(0);
  expect(dev.card.get(SYSTEM_PACKAGE_PATH)).toEqual(NEW.package);
  expect(dev.running()).toEqual(OLD.package);
  expect((await offer(dev)).remove).toBe(false);
  await expect(remove(dev)).rejects.toThrow('The old files are kept');
  await back(dev);
  expect(cardOf(dev)).toEqual(oldCard);
});

test('a package that hangs is left out after four boots, and the way back is taken then', async () => {
  const dev = fakeDevice();
  const failure = await update(dev, brought(packageOf(BUILD.B, FLAVOUR.hangs))).catch((e: unknown) => e);
  expect(failure).toBeInstanceOf(PackageNotStartedError);
  for (let boot = 1; boot <= 3; boot++) {
    dev.powerCycle();
    expect(dev.state.hung).toBe(true);
  }
  dev.powerCycle();
  expect(dev.state.hung).toBe(false);
  await back(dev);
  expect(dev.running()).toEqual(OLD.package);
});

test('a package that did not start is not started again without a word', async () => {
  const dev = fakeDevice();
  await expect(update(dev, brought(badPackage))).rejects.toThrow(PackageNotStartedError);
  dev.stopAfter(0);
  expect(await update(dev, brought(badPackage))).toMatchObject({ changed: false, didNotStart: true });
  expect(dev.steps).toEqual([]);
  await expect(
    updatePackage({
      session: dev.session,
      pkg: brought(badPackage),
      again: true,
      check: () => {},
      updateCardFiles: cardStep(dev, brought(badPackage)),
    }),
  ).rejects.toThrow(PackageNotStartedError);
});

/** A device whose update to B is complete, and the package of the update after it. */
async function updated() {
  const dev = fakeDevice();
  await update(dev);
  dev.stopAfter(0);
  return dev;
}
const NEXT = { package: packageOf(BUILD.C), service: serviceOf(BUILD.C), module: moduleOf(BUILD.C) };
const next = (dev: Device) => update(dev, brought(NEXT.package));
const nextCard = [NEXT.package, NEXT.service, NEXT.module];
/** What the card holds of the update to B: the old files of A. */
const oldKept = (dev: Device) => OLD_FILES.map((p) => dev.card.get(p));
const NEXT_STEPS = await stepsOf(next, update);
const PACKAGE_ONLY_STEPS = await stepsOf((dev) => update(dev, brought(packageOf(BUILD.P))), update);

describe('after a complete update', () => {
  test('the way back is there days later: after a power cycle, on any Workbench', async () => {
    const dev = await updated();
    dev.powerCycle();
    expect(await back(dev)).toEqual({ lines: ['The old system package is active again.'] });
    expect(dev.running()).toEqual(OLD.package);
    expect(cardOf(dev)).toEqual(oldCard);
    expect(leftovers(dev)).toEqual([]);
  });

  test('Remove Old Files frees the card and says what is lost', async () => {
    const dev = await updated();
    expect((await remove(dev)).lines).toEqual([
      'The old files are removed. The old system package cannot be put back after this.',
    ]);
    expect(leftovers(dev)).toEqual([]);
  });

  test('the next update keeps its own old files, and the ones before it go', async () => {
    const dev = await updated();
    await next(dev);
    expect(cardOf(dev)).toEqual(nextCard);
    expect([...dev.card.keys()].filter((p) => p.startsWith('digikit/update-old'))).toEqual([
      'digikit/update-old-2/services/a.dks',
      'digikit/update-old-2/modules/a.dkm',
      'digikit/update-old-2/system.dksp',
    ]);
    await back(dev);
    expect(cardOf(dev)).toEqual(newCard);
    expect(leftovers(dev)).toEqual([]);
  });

  test.each([
    ['a package that does not upload', 'put digikit/update-new/system.dksp'],
    ['a card file that cannot be written', `rename ${SERVICE}`],
  ])('the next update with %s leaves the way back as it was', async (_, what) => {
    const dev = await updated();
    const before = [...cardOf(dev), ...oldKept(dev)];
    if (what.startsWith('put')) dev.state.free = 1;
    else dev.stuck.add(SERVICE);
    await expect(next(dev)).rejects.toThrow();
    dev.stuck.clear();
    dev.state.free = 1_000_000;
    expect(await offer(dev, NEXT.package)).toMatchObject({ back: true, complete: true });
    expect([...cardOf(dev), ...oldKept(dev)]).toEqual(before);
  });

  test('a card without room for both refuses and names Remove Old Files', async () => {
    const dev = await updated();
    dev.state.free = 4;
    await expect(next(dev)).rejects.toThrow('Nothing was changed. Remove Old Files gives more room.');
    expect(dev.steps).toEqual([]);
  });

  test('the old files go only when the new files are on the card', async () => {
    const dev = await updated();
    await next(dev);
    const { steps } = dev;
    const at = (what: string) => steps.findIndex((s) => s.startsWith(what));
    expect(at('delete digikit/update-old/')).toBeGreaterThan(at(`put ${MODULE}`));
  });

  /** A next update that stopped after step `stop`, and a power cycle. */
  const cut = async (stop: number) => {
    const dev = await updated();
    dev.stopAfter(stop);
    await next(dev).catch(() => {});
    dev.stopAfter(0);
    dev.powerCycle();
    return dev;
  };

  test.each(each(NEXT_STEPS))('a next update stopped after step %i completes with the same step', async (stop) => {
    const dev = await cut(stop);
    await next(dev);
    expect(cardOf(dev)).toEqual(nextCard);
    expect(await offer(dev, NEXT.package)).toEqual(complete);
    await back(dev);
    expect(cardOf(dev)).toEqual(newCard);
  });

  test.each(each(NEXT_STEPS))('a next update stopped after step %i has a way back', async (stop) => {
    const dev = await cut(stop);
    expect((await offer(dev, NEXT.package)).back).toBe(true);
    await back(dev);
    expect([newCard, oldCard]).toContainEqual(cardOf(dev));
  });

  test('a module that the user deleted stays deleted, and its old copy is saved', async () => {
    const dev = await updated();
    dev.card.delete(MODULE);
    expect((await back(dev)).warnings).toEqual([
      'No longer at its place since the update: modules/a.dkm. It is not put back.',
    ]);
    expect(dev.card.has(MODULE)).toBe(false);
    const out = await anyway(dev);
    expect(out.lines).toContain('Not deleted, now on the card as: digikit/saved/modules/a.dkm.');
    expect(dev.card.has(MODULE)).toBe(false);
    expect(dev.card.get('digikit/saved/modules/a.dkm')).toEqual(OLD.module);
    expect(dev.card.get(SERVICE)).toEqual(OLD.service);
  });

  test('another Workbench installs the old package: a deleted module stays deleted, and nothing is written first', async () => {
    const dev = await updated();
    dev.card.delete(MODULE);
    dev.card.set(SYSTEM_PACKAGE_PATH, OLD.package);
    dev.powerCycle();
    dev.stopAfter(0);
    expect((await back(dev)).warnings).toContain(
      'No longer at its place since the update: modules/a.dkm. It is not put back.',
    );
    expect(dev.steps).toEqual([]);
    await expect(remove(dev)).rejects.toThrow('The old files are kept');
    expect(dev.card.has(MODULE)).toBe(false);
    await update(dev, brought(OLD.package));
    expect(dev.card.has(MODULE)).toBe(false);
  });

  /** A next update that changes only the package, cut after each of its steps. */
  const packageOnly = () => brought(packageOf(BUILD.P));

  test.each(each(PACKAGE_ONLY_STEPS))(
    'a next update of the package alone, stopped after step %i, keeps a way back',
    async (stop) => {
      const dev = await updated();
      dev.stopAfter(stop);
      await update(dev, packageOnly()).catch(() => {});
      dev.stopAfter(0);
      dev.powerCycle();
      expect((await offer(dev, packageOf(BUILD.P))).back).toBe(true);
      await anyway(dev);
      expect([OLD.package, NEW.package]).toContainEqual(dev.running());
    },
  );

  test('a service that was deleted is named and put back; a service and a port file added since are named', async () => {
    const dev = await updated();
    dev.card.delete(SERVICE);
    dev.card.set('services/mine.dks', Uint8Array.of(19, 1));
    dev.card.set('ports/mine.dkport', Uint8Array.of(70));
    expect((await back(dev)).warnings).toEqual([
      'Added or replaced since the update: ports/mine.dkport, services/mine.dks. It stays, and it may not load on the old version.',
      'No longer at its place since the update: services/a.dks. The old file is put back.',
    ]);
    await anyway(dev);
    expect(dev.card.get(SERVICE)).toEqual(OLD.service);
  });

  test('Put Back cut before its first step: the update is complete again, and a module deleted later stays deleted', async () => {
    const dev = await updated();
    dev.stopAfter(1);
    await expect(back(dev)).rejects.toThrow();
    dev.stopAfter(0);
    expect(dev.card.has('digikit/update-back')).toBe(true);
    expect(await offer(dev)).toEqual(complete);
    await update(dev);
    expect(dev.card.has('digikit/update-back')).toBe(false);
    dev.card.delete(MODULE);
    await update(dev);
    expect(dev.card.has(MODULE)).toBe(false);
    expect((await back(dev)).warnings).toEqual([
      'No longer at its place since the update: modules/a.dkm. It is not put back.',
    ]);
  });

  test('a module that the user installed since stays as it is', async () => {
    const dev = await updated();
    const added = userModule(2, true);
    dev.card.set('modules/mine.dkm', added);
    await anyway(dev);
    expect(dev.card.get('modules/mine.dkm')).toEqual(added);
  });

  test('a large project file and a flash are said before anything changes', async () => {
    const dev = await updated();
    dev.card.set('projects/003-A.dkp', new Uint8Array(20_000));
    dev.card.set('projects/archive/003-B-00000000.dkp', new Uint8Array(20_000));
    dev.state.core = 'another core';
    dev.stopAfter(0);
    const out = await back(dev);
    expect(out.warnings).toEqual([
      'The device was flashed after this update. The old system package may not start. If so, install the system package again.',
      'Project files larger than 16 KB: projects/003-A.dkp. An older digikit can write over them when you save the project.',
    ]);
    expect(out.lines.at(-1)).toBe('The old system package was not put back.');
    expect(dev.steps).toEqual([]);
    await anyway(dev);
    expect(dev.running()).toEqual(OLD.package);
  });
});

/** A service file is [name, abi]; a module file is one that needs the service. */
const headers = {
  header: (bytes: Uint8Array) => ({
    size: bytes.length,
    name: 'em/module',
    version: 0,
    group: null,
    role: bytes[0] === MODULE_NEEDS[0] ? 0 : 1,
    abi: bytes[1] ?? 0,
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
  const newService = Uint8Array.of(NEW.service[0]!, 5);
  const deps = {
    services: [serviceFileOf(headers, 'a', newService, fileHashHex(newService))!],
    ports: [{ stem: 'dt2-1.17', label: 'port', fw: '', path: port, bytes: Uint8Array.of(2), file_size: 1, hash: '' }],
    runtimeServices: new Set<number>(),
    runtimeIdentity: deviceRuntime,
  };
  const load = async () => ({ library: [], failed: [], deps });
  const now = await updateCardFiles({ session: dev.session, reader: headers, load });
  expect(now.written).toEqual([]);
  expect(now.notUpdated.filter((n) => n.reason === 'needs the update').map((n) => n.name)).toEqual([
    'a service',
    'dt2-1.17 port file',
  ]);
  const events: TransferEvent[] = [];
  dev.card.set(MODULE, MODULE_NEEDS);
  await ensureNeededServices(dev.session, headers, [MODULE], deps, (e) => events.push(e));
  expect(events.flatMap((e) => (e.event === 'refuse' ? [serviceRefusalText(e.refusal!)] : []))).toEqual([
    expect.stringContaining('The device needs the update'),
  ]);
  expect(dev.card.get(SERVICE)).toEqual(OLD.service);
  expect(await offer(dev)).toEqual({ install: 'other', back: false, remove: false });
});

test('with the package active, a card file of ours that differs is replaced; a second run writes nothing', async () => {
  const dev = fakeDevice();
  await update(dev);
  dev.card.set(SERVICE, OLD.service);
  dev.stopAfter(0);
  expect(await update(dev)).toEqual({
    changed: true,
    lines: [
      'The system package is already active.',
      'Card files updated: 1.',
      'Restart the device to load them.',
      KEPT,
    ],
  });
  expect(dev.card.get(SERVICE)).toEqual(NEW.service);
  dev.stopAfter(0);
  expect(await update(dev)).toEqual({ changed: false, lines: ['The system package is already active.', KEPT] });
  expect(dev.steps).toEqual([]);
});
