// The whole update after a flash (`setupAfterFlash`: card files, system package, default modules, selection) is idempotent: a second run changes
// nothing, and a run stopped after any one change of the card ends, when run again, with the card of a run that was not stopped.
import assert from 'node:assert/strict';
import { DkError, DkSession } from '@digi/dk-session';
import { CMD } from '@digi/dk-session/gen_proto';
import { BootedDevice } from './support/booted-device.ts';
import { expect, test } from 'vitest';
import { setupAfterFlash } from '@digi/workbench-core/firmware/flash-setup.ts';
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

async function update(dev: Device) {
  const { modules, deps } = await library();
  // a clock that moves only when a wait pauses: the boot waits cost no real time
  let now = 0;
  const clock = { now: async () => now, pause: async (ms: number) => void (now += ms), pollMs: 100 };
  const session = new DkSession(dev, { timeoutMs: 1, retries: 1, clock });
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
