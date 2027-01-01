// When the card step asks for a restart, and that Install writes a service that runs. The table of cards (card-table.test.ts) records the rest.
import { DkSession } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { updateCardFiles } from '@digi/workbench-core/card/update.ts';
import { createRestartDue, type RestartDue } from '@digi/workbench-core/card/restart.ts';
import { install } from '@digi/workbench-core/modules/dktransfer.ts';
import type { TransferEvent } from '@digi/workbench-core/modules/transfer-types.ts';
import { ONE, CardDevice } from './support/card-table.ts';
import { depsOf, headers, installableModule, needing, needsOf, service } from './support/dkm.ts';

const fx = service('fx');
const FX = 'services/fx.dks';
/** An older build of the same service: other bytes, the same header. */
const olderFx = fx.bytes.slice();
olderFx[0x70] ^= 1;
headers.derive(fx.bytes, olderFx, {});

const build = async () => (await installableModule(headers, needing('digikit/one', ['fx']), needsOf))!;

const sessionOf = (dev: CardDevice) => {
  let now = 0;
  const clock = { now: async () => now, pause: async (ms: number) => void (now += ms), pollMs: 100 };
  return new DkSession(dev, { timeoutMs: 1, retries: 1, clock });
};

const step = async (dev: CardDevice, restart?: RestartDue) => {
  const module = await build();
  return updateCardFiles({
    session: sessionOf(dev),
    reader: headers,
    load: async () => ({ library: [module], failed: [], deps: depsOf([fx], { ports: [] }) }),
    restart,
  });
};

/** A device that booted with these files. */
const booted = (files: Record<string, Uint8Array>) => {
  const dev = new CardDevice();
  dev.svcAbi = 0;
  for (const [path, bytes] of Object.entries(files)) dev.files.set(path, bytes);
  dev.selection = [ONE];
  dev.boot();
  return dev;
};

test('a run that stopped before the restart: the next one writes nothing and asks for it', async () => {
  const one = (await build()).bytes;
  const dev = booted({ [ONE]: one, [FX]: olderFx });
  // what a stopped run left: the card has the new service, the device runs the old one
  dev.files.set(FX, fx.bytes);
  expect(await step(dev)).toMatchObject({ written: [], restartDue: true });
  dev.boot();
  expect(await step(dev)).toMatchObject({ written: [], restartDue: false });
});

test('a try that wrote and then failed: the one that finds the files there still asks for the restart', async () => {
  const restart = createRestartDue();
  // a cut module that nothing runs: only the run itself knows that it wrote
  const module = (await build()).bytes;
  const dev = new CardDevice();
  dev.svcAbi = 0;
  dev.files.set(ONE, module.subarray(0, 0x200)).set(FX, fx.bytes);
  dev.busyAfterChange.add(ONE);
  await expect(step(dev, restart)).rejects.toThrow('E_BUSY');
  dev.busyAfterChange.clear();
  expect(await step(dev, restart)).toMatchObject({ written: [], restartDue: true });
});

test('Install writes a service that runs and says that it loads at the next restart', async () => {
  const module = await build();
  const dev = booted({ [ONE]: module.bytes, [FX]: olderFx });
  const events: TransferEvent[] = [];
  const deps = depsOf([fx], { ports: [] });
  await install(sessionOf(dev), headers, ['digikit/one'], [module], (e) => events.push(e), deps);
  expect(dev.files.get(FX)).toEqual(fx.bytes);
  expect(events.filter((e) => e.event === 'held').map((e) => e.path)).toEqual([FX]);
});

test('a module that the last boot refused, rewritten before a stop: the next run asks for the restart', async () => {
  const module = await build();
  const dev = booted({ [ONE]: module.bytes, [FX]: fx.bytes });
  // the boot refused the file that was there before; nothing of it is loaded, and the card holds our build now
  dev.loaded = [];
  dev.loadFailures = [{ name: 'digikit-one.dkm', result: -48 }];
  expect(await step(dev)).toMatchObject({ written: [], restartDue: true });
  // refused for room: the file is not why, so nothing is asked again
  dev.loadFailures = [{ name: 'digikit-one.dkm', result: -78 }];
  expect(await step(dev)).toMatchObject({ written: [], restartDue: false });
});
