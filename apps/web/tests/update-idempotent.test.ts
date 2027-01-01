// The whole update after a flash (`setupAfterFlash`: card files, system package, default modules, selection) is idempotent: a second run changes
// nothing, and a run stopped after any one change of the card ends, when run again, with the card of a run that was not stopped.
import assert from 'node:assert/strict';
import { DkError, DkSession, fileHashHex } from '@digi/dk-session';
import { CMD } from '@digi/dk-session/gen_proto';
import { BootedDevice } from './support/booted-device.ts';
import { expect, test } from 'vitest';
import { setupAfterFlash } from '@digi/workbench-core/firmware/flash-setup.ts';
import { provision } from '@digi/workbench-core/firmware/provisioner.ts';
import type { Begun } from '@digi/workbench-core/card/kept-update.ts';
import { restorePackage } from '@digi/workbench-core/firmware/package-restore.ts';
import { updateCardFiles } from '@digi/workbench-core/card/update.ts';
import type { SystemPackage } from '@digi/workbench-core/runtime/activate-system-package.ts';
import { SYSTEM_PACKAGE_PATH } from '@digi/workbench-core/runtime/system-package.ts';
import { dkm, depsOf, headers, installableModule, needing, needsOf, service } from './support/dkm.ts';

const RUNTIME = 0x204;
const PACKAGE = new Uint8Array(3000).fill(5);
const OLD_PACKAGE = new Uint8Array(3000).fill(4);

/** The commands that change the card or the selection, and the restart. */
const CHANGES: number[] = [CMD.END, CMD.DELETE, CMD.RENAME, CMD.SELECT];

const moduleName = (file: Uint8Array): string => {
  const raw = file.subarray(0x40, 0x60);
  return new TextDecoder().decode(raw.subarray(0, raw.indexOf(0)));
};
const leaf = (path: string): string => path.slice(path.lastIndexOf('/') + 1);

/** A fake device that boots what its selection names, and that can lose the cable right after a change. */
class Device extends BootedDevice {
  /** The changes done so far; after `stopAfter` of them nothing is answered. */
  changed: string[] = [];
  stopAfter = Infinity;

  override send(msg: Uint8Array): void {
    if (this.changed.length >= this.stopAfter) throw new DkError({ error: 'cable out', kind: 'cancelled' });
    super.send(msg);
  }

  override handle(cmd: number, seq: number, body: Uint8Array): Uint8Array | undefined {
    const reply = super.handle(cmd, seq, body);
    if (CHANGES.includes(cmd)) this.changed.push(this.seen.at(-1)!);
    if (cmd === CMD.RESTART) this.load();
    return reply;
  }

  /** What a boot reports of the selection: LOADS names its files, MODULES the modules of those that are there. */
  load(): void {
    const there = this.selection.filter((p) => this.files.get(p)?.length);
    this.loaded = there.map((p) => moduleName(this.files.get(p)!));
    this.takeCard();
    this.loadFailures = this.selection.map((p) => ({ name: leaf(p), result: there.includes(p) ? 0 : -1, state: 1 }));
  }
}

const build = async (bytes: Uint8Array) => (await installableModule(headers, bytes, needsOf))!;

async function library() {
  const modules = await Promise.all(['digikit/one', 'digikit/two'].map((id) => build(needing(id, ['fx']))));
  return { modules, deps: depsOf([service('fx')], { ports: [] }) };
}

const ONE = 'modules/machine/digikit-one.dkm';
const TWO = 'modules/machine/digikit-two.dkm';
const OTHER = 'modules/machine/em-other.dkm';
const old = (id: string, salt: number) => dkm(id, { machine: 1, version: 0x000101, salt });

/** The card after a flash: an old service, the old package and the modules, all of them selected. */
function card(files: Record<string, Uint8Array>, selection: string[]): Device {
  const dev = new Device();
  dev.bootReports = true;
  dev.files.set(SYSTEM_PACKAGE_PATH, OLD_PACKAGE);
  dev.files.set('services/fx.dks', dkm('svc/fx', { size: 640 }));
  for (const [path, bytes] of Object.entries(files)) dev.files.set(path, bytes);
  dev.selection = [...selection];
  dev.load();
  return dev;
}

const CARDS: [string, () => Device][] = [
  ['old modules of ours', () => card({ [ONE]: old('digikit/one', 3), [TWO]: old('digikit/two', 4) }, [ONE, TWO])],
  [
    'a damaged file of ours',
    () => card({ [ONE]: old('digikit/one', 3), [TWO]: old('digikit/two', 4).subarray(0, 0xa0) }, [ONE, TWO]),
  ],
  [
    'a file of ours at an old path',
    () =>
      card({ [ONE]: old('digikit/one', 3), 'modules/digikit-two.dkm': old('digikit/two', 4) }, [
        ONE,
        'modules/digikit-two.dkm',
      ]),
  ],
  [
    'a second copy of ours',
    () =>
      card(
        {
          [ONE]: old('digikit/one', 3),
          [TWO]: old('digikit/two', 4),
          'modules/tool/two-again.dkm': old('digikit/two', 6),
        },
        [ONE, TWO],
      ),
  ],
  [
    'a module of another author that is left',
    () => card({ [ONE]: old('digikit/one', 3), [OTHER]: needing('em/other', ['gone']) }, [ONE, OTHER]),
  ],
];

const pkg: SystemPackage = {
  runtime: RUNTIME,
  bytes: PACKAGE,
  plan: async ({ moduleSupport, verifiedPackageOnCard }) =>
    moduleSupport && verifiedPackageOnCard ? [] : ['put', 'verify', 'restart', 'wait_for_boot', 'confirm_support'],
};

async function sessionAndLibrary(dev: Device) {
  const { modules, deps } = await library();
  // a clock that moves only when a wait pauses: the boot waits cost no real time
  let now = 0;
  const clock = { now: async () => now, pause: async (ms: number) => void (now += ms), pollMs: 100 };
  return { session: new DkSession(dev, { timeoutMs: 1, retries: 1, clock }), modules, deps };
}

async function update(dev: Device) {
  const { session, modules, deps } = await sessionAndLibrary(dev);
  return setupAfterFlash({
    session,
    device: 'dt2',
    ids: ['digikit/one'],
    modules,
    deps,
    reader: headers,
    systemPackage: pkg,
  });
}

/** The Provisioner as the Workbench runs it with a new package: after a flash (`always`), and at the emulator's start (`if-needed`). */
const provisioned = (cardFiles: 'always' | 'if-needed') => async (dev: Device) => {
  const { session, modules, deps } = await sessionAndLibrary(dev);
  await provision(
    {
      check: () => {},
      progress: () => {},
      session: async () => session,
      updateCardFiles: (brought, _progress, restart) =>
        updateCardFiles({
          session,
          reader: headers,
          load: async () => ({ library: modules, failed: [], deps }),
          brought,
          restart,
        }),
      log: () => {},
    },
    { run: async () => ({ kind: 'skipped' }) },
    {
      device: 'dt2',
      where: 'device',
      cardFiles,
      systemPackage: { read: async () => pkg, identity: { device: 'dt2' } },
      defaults: false,
    },
  );
  return { ok: true };
};

const ROUTES = {
  'wb flash': update,
  flash: provisioned('always'),
  'emulator start': provisioned('if-needed'),
};

const OLD_SERVICE = dkm('svc/fx', { size: 640 });
/** An update to another package, not finished: the old package and the old service are kept, and what it wrote is in place. */
const openUpdate = () => {
  const kept = new Uint8Array(3000).fill(3);
  const live = card({ [ONE]: old('digikit/one', 3) }, [ONE]);
  const written = live.files.get('services/fx.dks')!;
  live.files.set('digikit/update-old/system.dksp', kept);
  live.files.set('digikit/update-old/services/fx.dks', OLD_SERVICE.slice().fill(1, 0x200));
  const entry = (was: string, is: Uint8Array) => ({ old: was, ours: [fileHashHex(is)] });
  const record = {
    to: fileHashHex(OLD_PACKAGE),
    files: {
      [SYSTEM_PACKAGE_PATH]: entry(fileHashHex(kept), OLD_PACKAGE),
      'services/fx.dks': entry(fileHashHex(live.files.get('digikit/update-old/services/fx.dks')!), written),
    },
  };
  live.files.set('digikit/update', new TextEncoder().encode(JSON.stringify(record)));
  return live;
};

const updateFiles = (dev: Device) =>
  Object.fromEntries(
    [...dev.files].filter(([p]) => p.startsWith('digikit/update')).map(([p, b]) => [p, fileHashHex(b)]),
  );

test.each(Object.entries(ROUTES))(
  '%s over an open update brings the card files with the package; the kept files and the way back stay',
  async (_route, run) => {
    const whole = openUpdate();
    const kept = updateFiles(whole);
    const oldService = whole.files.get('digikit/update-old/services/fx.dks')!;
    await sameWhenRepeated(openUpdate, whole, run);
    const { deps } = await library();
    assert.deepEqual(whole.files.get(SYSTEM_PACKAGE_PATH), PACKAGE);
    assert.deepEqual(whole.files.get('services/fx.dks'), deps.services[0].bytes);
    assert.deepEqual(updateFiles(whole), kept);
    const { session } = await sessionAndLibrary(whole);
    await restorePackage({ session, check: () => {} });
    assert.deepEqual(whole.files.get('services/fx.dks'), oldService);
  },
);

/** A run twice, and a run stopped after each change and run again, end the same. */
async function sameWhenRepeated(make: () => Device, whole: Device, run: (dev: Device) => Promise<unknown>) {
  await run(whole);
  const end = state(whole);
  whole.changed = [];
  await run(whole);
  assert.deepEqual(state(whole), end);
  for (let stop = 1; ; stop++) {
    const dev = make();
    dev.stopAfter = stop;
    await run(dev).catch(() => {});
    if (dev.changed.length < stop) break;
    dev.stopAfter = Infinity;
    await run(dev);
    assert.deepEqual(state(dev), end, `stopped after change ${stop} (${dev.changed[stop - 1]})`);
  }
}

/** A service that only the old module needs, and that the update did not replace: no build of it is in the library. */
const KEPT_SERVICE = service('old').bytes;

/** A complete update, before the device was flashed: the old package, module and service are kept. */
const completeUpdate = () => {
  const dev = openUpdate();
  const record = JSON.parse(new TextDecoder().decode(dev.files.get('digikit/update'))) as Begun;
  const oldModule = needing('digikit/one', ['old']);
  dev.files.set('services/old.dks', KEPT_SERVICE);
  dev.files.set(`digikit/update-old/${ONE}`, oldModule);
  record.files[ONE] = { old: fileHashHex(oldModule), ours: [fileHashHex(dev.files.get(ONE)!)] };
  const done = { ...record, complete: true, core: 'the core before the flash' };
  dev.files.set('digikit/update', new TextEncoder().encode(JSON.stringify(done)));
  return dev;
};

test.each(Object.entries(ROUTES))(
  '%s after a complete update keeps what the way back needs; the old system is put back with a warning',
  async (_route, run) => {
    const whole = completeUpdate();
    const kept = updateFiles(whole);
    const oldModule = whole.files.get(`digikit/update-old/${ONE}`)!;
    const oldService = whole.files.get('digikit/update-old/services/fx.dks')!;
    await sameWhenRepeated(completeUpdate, whole, run);
    assert.deepEqual(whole.files.get(SYSTEM_PACKAGE_PATH), PACKAGE);
    assert.deepEqual(updateFiles(whole), kept);
    const { session } = await sessionAndLibrary(whole);
    const said: string[] = [];
    await restorePackage({ session, check: () => {}, proceed: async (lines) => (said.push(...lines), true) });
    expect(said[0]).toMatch(/flashed after this update/);
    assert.deepEqual(whole.files.get(ONE), oldModule);
    assert.deepEqual(whole.files.get('services/fx.dks'), oldService);
    // no module in place needed it any more, and the way back does not bring it
    assert.deepEqual(whole.files.get('services/old.dks'), KEPT_SERVICE);
  },
);

/** What the update is for: the files and the selection. */
const state = (dev: Device) => ({
  files: Object.fromEntries([...dev.files].map(([p, b]) => [p, Buffer.from(b).toString('base64')])),
  selection: dev.selection,
});

test.each(CARDS)('%s: a second run changes nothing and restarts nothing', async (_what, make) => {
  const dev = make();
  assert.equal((await update(dev)).ok, true);
  const after = state(dev);
  dev.seen = [];
  dev.changed = [];
  assert.equal((await update(dev)).ok, true);
  assert.deepEqual(dev.changed, []);
  expect(dev.seen.filter((c) => c === 'BEGIN' || c === 'RESTART')).toEqual([]);
  assert.deepEqual(state(dev), after);
});

test.each(CARDS)('%s: a run stopped after any change ends as one that was not, when run again', async (_what, make) => {
  const whole = make();
  await update(whole);
  assert.ok(whole.changed.length > 0);
  for (let stop = 1; stop <= whole.changed.length; stop++) {
    const dev = make();
    dev.stopAfter = stop;
    await update(dev);
    dev.stopAfter = Infinity;
    const again = await update(dev);
    assert.equal(again.ok, true, `stopped after change ${stop} (${whole.changed[stop - 1]}): ${JSON.stringify(again)}`);
    assert.deepEqual(state(dev), state(whole), `stopped after change ${stop} (${whole.changed[stop - 1]})`);
  }
});
