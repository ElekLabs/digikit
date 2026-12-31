// What the card files become for a brought package (packages/workbench-core/src/card/update-plan.ts), over fake module and service files.
import assert from 'node:assert/strict';
import { fileHashHex } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { uncompiledModule } from '@digi/workbench-core/modules/library-module.ts';
import { cardFile, type CardFile } from '@digi/workbench-core/card/contents.ts';
import { planCardUpdate, roomNeeded } from '@digi/workbench-core/card/update-plan.ts';
import { nameHash } from '@digi/workbench-core/modules/services.ts';
import { dkm, depsOf, headers, installableModule, needing, needsOf, service, V1_0, withTable } from './support/dkm.ts';

const entry = (path: string, bytes: Uint8Array) => ({ path, size: bytes.length, hash: fileHashHex(bytes) });
const onCard = (path: string, bytes: Uint8Array): CardFile => cardFile(headers, entry(path, bytes), { head: bytes });
const module = async (id: string) => (await installableModule(headers, needing(id, ['fx']), needsOf))!;
const pathOf = (id: string) => `modules/machine/${id.replace('/', '-')}.dkm`;
/** A file on the card that no version refuses. */
const fine = (id: string, version = 0x000101) => dkm(id, { machine: 1, version, salt: version & 255 || 3 });
/** A file on the card that needs a service no library has: the new version refuses it. */
const refused = (id: string) => withTable(dkm(id, { machine: 1, salt: 7 }), 0, [[nameHash('gone'), V1_0, true]]);

const fx = service('fx');
const staleFx = dkm('svc/fx', { size: 640 });

async function plan(modules: CardFile[], libraryIds: string[], failed: string[] = []) {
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
  const one = await module('digikit/one');
  const out = await plan([onCard(one.path, fine('digikit/one'))], ['digikit/one']);
  assert.deepEqual(
    out.writes.map((w) => [w.path, w.replaces]),
    [
      ['services/fx.dks', staleFx.length],
      [one.path, 700],
    ],
  );
  assert.deepEqual(out.updated, ['digikit/one']);
  assert.deepEqual(out.notUpdated, []);
});

test('another author: a file that loads is left; a refused one gets the library build, or is named with the reason', async () => {
  const out = await plan(
    [
      onCard(pathOf('em/fine'), fine('em/fine')),
      onCard(pathOf('ext/fits'), refused('ext/fits')),
      onCard(pathOf('ext/none'), refused('ext/none')),
      onCard(pathOf('ext/broken'), refused('ext/broken')),
    ],
    ['em/fine', 'ext/fits'],
    ['ext/broken'],
  );
  assert.deepEqual(out.updated, ['ext/fits']);
  assert.deepEqual(out.notUpdated, [
    { name: 'ext/broken', reason: 'did not build' },
    { name: 'ext/none', reason: 'no build for this version' },
  ]);
});

test('a digikit file is left only when newer and loadable, or a copy', async () => {
  const newer = await plan([onCard(pathOf('digikit/one'), fine('digikit/one', 0x000900))], ['digikit/one']);
  assert.deepEqual(newer.notUpdated, [{ name: 'digikit/one', reason: 'newer on the card' }]);
  const copy = await plan(
    [onCard(pathOf('digikit/one'), fine('digikit/one')), onCard('modules/one.dkm', fine('digikit/one'))],
    ['digikit/one'],
  );
  assert.deepEqual(copy.notUpdated, [{ name: 'digikit/one', reason: 'copy' }]);
});

test('a module that did not compile has no bytes to write: the card file stays and is named', async () => {
  const one = await module('digikit/one');
  // what `compileTicked` leaves of a module that does not build: its source row, at the same card path
  const row = uncompiledModule({ id: 'digikit/one', version: '0.1.3', group: 'Machines', needs: [], requires: [] });
  const out = planCardUpdate({
    modules: [onCard(one.path, fine('digikit/one'))],
    providers: [entry('services/fx.dks', staleFx)],
    library: [{ ...row, path: one.path }],
    failed: ['digikit/one'],
    deps: depsOf([fx]),
    reader: headers,
    target: { version: 0x205, fingerprint: null, fw: null },
  });
  assert.deepEqual(
    out.writes.map((w) => w.path),
    ['services/fx.dks'],
  );
  assert.deepEqual(out.updated, []);
  assert.deepEqual(out.notUpdated, [{ name: 'digikit/one', reason: 'did not build' }]);
});

test('the only file of a module outside its library path is the module: it is updated where it is', async () => {
  for (const path of ['modules/digikit-one.dkm', 'modules/tool/digikit-one.dkm']) {
    const out = await plan([onCard(path, fine('digikit/one'))], ['digikit/one']);
    assert.deepEqual(out.updated, ['digikit/one'], path);
    assert.deepEqual(
      out.writes.map((w) => w.path),
      ['services/fx.dks', path],
    );
    assert.deepEqual(out.notUpdated, []);
  }
});

test('a file that has the library bytes is not written again', async () => {
  const one = await module('digikit/one');
  const out = await plan([onCard(one.path, one.bytes)], ['digikit/one']);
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
