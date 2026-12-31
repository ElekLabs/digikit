// The card plan (packages/workbench-core/src/firmware/card-plan.ts): the files a fresh card is prepared with are the files the after-boot install writes.
// The after-boot side runs for real (the system package writer, `installDefaults` over `install`, over the fake device that keeps files and the selection);
// the plan is worked out from the same inputs. Where the card build encodes the seed into the store: apps/desktop/src-tauri/src/workspace/prepared/tests.rs.
import assert from 'node:assert/strict';
import { DkSession } from '@digi/dk-session';
import { FakeDevice } from '@digi/test-support/fakedevice';
import { expect, test } from 'vitest';
import { cardRequest, planCard, type CardInputs } from '@digi/workbench-core/firmware/card-plan.ts';
import {
  DefaultModuleError,
  installDefaults,
  type DefaultOps,
} from '@digi/workbench-core/firmware/default-modules-core.ts';
import type { ProvisionPlan } from '@digi/workbench-core/firmware/provisioner.ts';
import { install, libraryModule } from '@digi/workbench-core/modules/dktransfer.ts';
import { setFitReader } from '@digi/workbench-core/modules/fit.ts';
import { addToSelection } from '@digi/workbench-core/transfer/boot-selection.ts';
import { systemPackageStore, SYSTEM_PACKAGE_PATH } from '@digi/workbench-core/runtime/system-package.ts';
import {
  FW,
  FW_OTHER,
  PORT_NEED,
  depsOf,
  everythingFits,
  headers,
  needing,
  needsOf,
  portFile,
  service,
} from './support/dkm.ts';

setFitReader(everythingFits);

const PACKAGE = Uint8Array.from({ length: 3000 }, (_, i) => (i * 7 + 1) & 255);
const IDENTITY = { version: 0x010000, fingerprint: null, fw: FW };

async function setup(ports = [portFile('dt-1')]) {
  const lfo = service('lfo', PORT_NEED);
  const fx = service('fx');
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['lfo']), needsOf))!;
  const shot = (await libraryModule(headers, needing('someone/shot', ['fx']), needsOf))!;
  const plain = (await libraryModule(headers, needing('someone/plain', []), needsOf))!;
  const inputs: CardInputs = {
    library: [pluck, shot, plain],
    failures: {},
    deps: depsOf([lfo, fx], { ports }),
    reader: headers,
    identity: IDENTITY,
    selected: [],
  };
  const plan: Pick<ProvisionPlan, 'device' | 'systemPackage' | 'defaults'> = {
    device: 'a-device',
    systemPackage: {
      read: async () => ({ runtime: IDENTITY.version, bytes: PACKAGE, plan: async () => [] }),
      identity: { device: 'a-device' },
    },
    defaults: true,
  };
  return { inputs, plan, installer: { ticked: () => ['someone/pluck', 'someone/shot', 'someone/plain'] } };
}

/** The after-boot install of the same plan on a fresh device: the package put, then the defaults over the protocol session. */
async function afterBoot(inputs: CardInputs, ids: string[]) {
  const dev = new FakeDevice();
  dev.imageId = '1122334455667788';
  dev.svcAbi = 0;
  dev.fwId = FW;
  const s = new DkSession(dev, { timeoutMs: 20, retries: 1 });
  await systemPackageStore(s, PACKAGE, { info: await s.info(), check: () => {} }).put();
  const ops: DefaultOps = {
    build: async () => inputs.failures,
    pathOf: (id) => inputs.library.find((m) => m.id === id)?.path,
    waitForRuntime: async () => {},
    upload: async (id) =>
      (await install(s, headers, [id], inputs.library, undefined, inputs.deps)).uploaded.includes(id)
        ? 'uploaded'
        : 'same',
    loaded: async () => [],
    addToSelection: async (paths) => {
      await addToSelection(s, paths);
      return undefined;
    },
    restart: async () => ids,
  };
  await installDefaults(ops, ids);
  return dev;
}

test('the prepared card holds the files and the selection the after-boot install writes, byte for byte', async () => {
  const { inputs, plan, installer } = await setup();
  const ids = installer.ticked();
  const dev = await afterBoot(inputs, ids);
  const card = await planCard(plan, installer, inputs);
  // the after-boot install puts the files module by module, so its order is its own: the card is the same set
  assert.deepEqual(card.files.map((f) => f.path).toSorted(), [...dev.files.keys()].toSorted(), 'the same files');
  for (const f of card.files) assert.deepEqual(f.bytes, dev.files.get(f.path), f.path);
  assert.deepEqual(card.selection, dev.selection);
  assert.ok(
    card.files.some((f) => f.path.startsWith('ports/')) && card.files.some((f) => f.path === 'services/fx.dks'),
  );
  assert.deepEqual(card.files[0].path, SYSTEM_PACKAGE_PATH);
});

test('the request names the store paths and where the host reads each, and carries no bytes', async () => {
  const { inputs, plan, installer } = await setup();
  const card = await planCard(plan, installer, inputs);
  const request = cardRequest(card);
  assert.deepEqual(
    request.files.map((f) => f.path),
    card.files.map((f) => f.path),
  );
  assert.deepEqual(request.files[0].from, { kind: 'package' });
  assert.deepEqual(request.files.find((f) => f.path === 'services/fx.dks')!.from, {
    kind: 'library',
    device: 'a-device',
    file: 'fx.dks',
  });
  assert.ok(request.files.every((f) => !('bytes' in f)));
  assert.deepEqual(request.selection, card.selection);
});

test('the plan follows the Provisioner plan: no package step, no defaults', async () => {
  const { inputs, plan, installer } = await setup();
  const none = await planCard({ ...plan, systemPackage: undefined, defaults: false }, installer, inputs);
  assert.deepEqual(none, { files: [], selection: [], setUp: false });
  const onlyPackage = await planCard({ ...plan, defaults: false }, installer, inputs);
  assert.deepEqual(
    onlyPackage.files.map((f) => f.path),
    [SYSTEM_PACKAGE_PATH],
  );
  assert.deepEqual(onlyPackage.selection, []);
  const noneTicked = await planCard(plan, { ticked: () => [] }, inputs);
  assert.deepEqual(
    noneTicked.files.map((f) => f.path),
    [SYSTEM_PACKAGE_PATH],
  );
  // the card is set up exactly when the defaults are on it: a package alone leaves the after-boot install of later ticks
  assert.deepEqual(
    [onlyPackage.setUp, noneTicked.setUp, (await planCard(plan, installer, inputs)).setUp],
    [false, false, true],
  );
});

test("the selection keeps what the card already selects, then the plan's modules, without repeats", async () => {
  const { inputs, plan, installer } = await setup();
  const own = 'modules/machine/own.dkm';
  const all = await planCard(plan, installer, { ...inputs, selected: [own] });
  assert.deepEqual(all.selection, [own, ...(await planCard(plan, installer, inputs)).selection]);
  const again = await planCard(plan, installer, { ...inputs, selected: all.selection });
  assert.deepEqual(again.selection, all.selection);
});

test('a module that did not build, or whose service has no match, is named as in the after-boot install', async () => {
  const { inputs, plan, installer } = await setup();
  await expect(planCard(plan, installer, { ...inputs, failures: { 'someone/shot': 'E1' } })).rejects.toThrow(
    new DefaultModuleError('someone/shot', 'it did not build: E1'),
  );
  const noPort = await setup([portFile('other', FW_OTHER)]);
  await expect(planCard(noPort.plan, noPort.installer, noPort.inputs)).rejects.toThrow(
    /someone\/pluck: not installed: it needs the port service/,
  );
});
