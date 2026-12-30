// What the card files become for a brought package (packages/workbench-core/src/firmware/card-update-plan.ts), over fake module and service files.
import assert from 'node:assert/strict';
import { fileHashHex } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { planCardUpdate, roomNeeded, type CardModule } from '@digi/workbench-core/firmware/card-update-plan.ts';
import { nameHash } from '@digi/workbench-core/modules/services.ts';
import { dkm, depsOf, headers, installableModule, needing, needsOf, service, V1_0, withTable } from './support/dkm.ts';

const entry = (path: string, bytes: Uint8Array) => ({ path, size: bytes.length, hash: fileHashHex(bytes) });
const onCard = (path: string, bytes: Uint8Array): CardModule => ({ ...entry(path, bytes), header: bytes });
const module = async (id: string) => (await installableModule(headers, needing(id, ['fx']), needsOf))!;
const pathOf = (id: string) => `modules/machine/${id.replace('/', '-')}.dkm`;
/** A file on the card that no version refuses. */
const fine = (id: string, version = 0x000101) => dkm(id, { machine: 1, version, salt: version & 255 || 3 });
/** A file on the card that needs a service no library has: the new version refuses it. */
const refused = (id: string) => withTable(dkm(id, { machine: 1, salt: 7 }), 0, [[nameHash('gone'), V1_0, true]]);

const fx = service('fx');
const staleFx = dkm('svc/fx', { size: 640 });

async function plan(modules: CardModule[], libraryIds: string[], failed: string[] = []) {
  return planCardUpdate({
    modules,
    providers: [entry('services/fx.dks', staleFx)],
    library: await Promise.all(libraryIds.map(module)),
    failed,
    deps: depsOf([fx]),
    reader: headers,
    target: { version: 0x205, fingerprint: null, fw: null },
  });
}

test('services and digikit modules go up, services first', async () => {
  const pluck = await module('digikit/pluck');
  const out = await plan([onCard(pluck.path, fine('digikit/pluck'))], ['digikit/pluck']);
  assert.deepEqual(
    out.writes.map((w) => [w.path, w.replaces]),
    [
      ['services/fx.dks', staleFx.length],
      [pluck.path, 700],
    ],
  );
  assert.deepEqual(out.updated, ['digikit/pluck']);
  assert.deepEqual(out.notUpdated, []);
});

test('another author: a file that loads is left; a refused one gets the library build, or is named with the reason', async () => {
  const out = await plan(
    [
      onCard(pathOf('em/fine'), fine('em/fine')),
      onCard(pathOf('tom/fits'), refused('tom/fits')),
      onCard(pathOf('tom/tb303'), refused('tom/tb303')),
      onCard(pathOf('tom/broken'), refused('tom/broken')),
    ],
    ['em/fine', 'tom/fits'],
    ['tom/broken'],
  );
  assert.deepEqual(out.updated, ['tom/fits']);
  assert.deepEqual(out.notUpdated, [
    { name: 'tom/broken', reason: 'did not build' },
    { name: 'tom/tb303', reason: 'no build for this version' },
  ]);
});

test('a digikit file is left only when newer and loadable, or a copy', async () => {
  const newer = await plan([onCard(pathOf('digikit/pluck'), fine('digikit/pluck', 0x000900))], ['digikit/pluck']);
  assert.deepEqual(newer.notUpdated, [{ name: 'digikit/pluck', reason: 'newer on the card' }]);
  const copy = await plan(
    [onCard(pathOf('digikit/pluck'), fine('digikit/pluck')), onCard('modules/pluck.dkm', fine('digikit/pluck'))],
    ['digikit/pluck'],
  );
  assert.deepEqual(copy.notUpdated, [{ name: 'digikit/pluck', reason: 'copy' }]);
});

test('a file that has the library bytes is not written again', async () => {
  const pluck = await module('digikit/pluck');
  const out = await plan([onCard(pluck.path, pluck.bytes)], ['digikit/pluck']);
  assert.deepEqual(
    out.writes.map((w) => w.path),
    ['services/fx.dks'],
  );
  expect(out.updated).toEqual([]);
});

test('the room is the peak over the writes in order, in whole sectors', () => {
  const w = (size: number, replaces: number) => ({ bytes: { length: size }, replaces });
  assert.equal(roomNeeded([]), 0);
  assert.equal(roomNeeded([w(100, 100)]), 512);
  assert.equal(roomNeeded([w(1024, 0), w(600, 600)]), 2048);
  assert.equal(roomNeeded([w(512, 4096), w(1024, 0)]), 512);
});
