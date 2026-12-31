// The card files step of an update (packages/workbench-core/src/firmware/card-update.ts) over the fake device: what a stopped run leaves and the next
// run does, and the room check.
import assert from 'node:assert/strict';
import { DkSession } from '@digi/dk-session';
import { FakeDevice } from '@digi/test-support/fakedevice';
import { expect, test } from 'vitest';
import { cardUpdateLines, updateCardFiles } from '@digi/workbench-core/firmware/card-update.ts';
import { dkm, depsOf, headers, installableModule, needing, needsOf, service } from './support/dkm.ts';

const PACKAGE = new Uint8Array(3000).fill(5);
const OLD_PACKAGE = new Uint8Array(3000).fill(4);

async function rig() {
  const dev = new FakeDevice();
  const fx = service('fx');
  const modules = await Promise.all(
    ['digikit/one', 'digikit/two'].map(async (id) => (await installableModule(headers, needing(id, ['fx']), needsOf))!),
  );
  dev.files.set('digikit/system.dksp', OLD_PACKAGE);
  dev.files.set('services/fx.dks', dkm('svc/fx', { size: 640 }));
  for (const [i, m] of modules.entries())
    dev.files.set(m.path, dkm(m.id, { machine: 1, version: 0x000101, salt: 3 + i }));
  dev.selection = modules.map((m) => m.path);
  const session = new DkSession(dev, { timeoutMs: 20, retries: 1 });
  const run = (runtime = 0x205) =>
    updateCardFiles({
      session,
      reader: headers,
      load: async () => ({ library: modules, failed: [], deps: depsOf([fx]) }),
      brought: { runtime, bytes: PACKAGE },
    });
  const want = new Map([['services/fx.dks', fx.bytes], ...modules.map((m) => [m.path, m.bytes] as const)]);
  const current = () => [...want].filter(([p, bytes]) => Buffer.from(dev.files.get(p)!).equals(Buffer.from(bytes)));
  return { dev, session, fx, modules, run, want, current };
}

test('a run writes the service and then the modules; the selection and the package are not touched', async () => {
  const { dev, run, want, current } = await rig();
  const selected = [...dev.selection];
  const r = await run();
  assert.deepEqual(r.written, [...want.keys()]);
  assert.equal(current().length, want.size);
  assert.deepEqual(dev.selection, selected);
  assert.deepEqual(dev.files.get('digikit/system.dksp'), OLD_PACKAGE);
  assert.deepEqual(cardUpdateLines(r), ['Card files updated: 3.']);
  assert.deepEqual((await run()).written, [], 'a repeat writes nothing');
});

test.each([1, 2, 3])('a run stopped at write %i keeps every file whole; the next run does the rest', async (stop) => {
  const { session, run, want, current } = await rig();
  const put = session.put.bind(session);
  let n = 0;
  session.put = async (...args) => {
    if (++n === stop) throw new Error('cable out');
    return put(...args);
  };
  await expect(run()).rejects.toThrow('cable out');
  assert.equal(current().length, stop - 1);
  session.put = put;
  assert.equal((await run()).written.length, want.size - (stop - 1));
  assert.equal(current().length, want.size);
});

test('too little room: it says how much is missing and writes and deletes nothing', async () => {
  const { dev, run } = await rig();
  dev.free = 1000;
  const before = new Map(dev.files);
  await expect(run()).rejects.toThrow(/Not enough card space\. .+ more is necessary\. Nothing was changed/);
  assert.deepEqual(dev.files, before);
  expect(dev.seen.filter((c) => c === 'BEGIN' || c === 'DELETE')).toEqual([]);
});

test('an update and then back: each time every file is the one of the package that was brought', async () => {
  const { dev, session, modules, run } = await rig();
  // the newer builds are for a runtime that the older version refuses
  for (const m of modules) headers.derive(m.bytes, m.bytes, { runtime: 0x300 });
  await run(0x300);
  const newer = modules.map((m) => [m.path, m.bytes] as const);
  const fx = service('fx', [[0x1234, 0, false]]);
  const older = await Promise.all(
    modules.map(
      async (m) => (await installableModule(headers, dkm(m.id, { machine: 1, version: 0x000100, salt: 9 }), needsOf))!,
    ),
  );
  await updateCardFiles({
    session,
    reader: headers,
    load: async () => ({ library: older, failed: [], deps: depsOf([fx]) }),
    brought: { runtime: 0x205, bytes: PACKAGE },
  });
  for (const [path, bytes] of [['services/fx.dks', fx.bytes] as const, ...older.map((m) => [m.path, m.bytes] as const)])
    assert.deepEqual(dev.files.get(path), bytes, path);
  await run(0x300);
  for (const [path, bytes] of newer) assert.deepEqual(dev.files.get(path), bytes, path);
});

test('an empty module file on the card does not stop the run', async () => {
  const { dev, run, want } = await rig();
  dev.files.set('modules/tool/empty.dkm', new Uint8Array(0));
  const r = await run();
  assert.deepEqual(r.written, [...want.keys()]);
  assert.deepEqual(r.notUpdated, [{ name: 'empty', reason: 'unreadable' }]);
});

test.each([
  ['empty', new Uint8Array(0)],
  ['without a header', new Uint8Array(800).fill(7)],
])('a library file that is %s replaces no card file: nothing is sent', async (_what, bytes) => {
  const { dev, session, fx, modules } = await rig();
  const before = new Map(dev.files);
  await expect(
    updateCardFiles({
      session,
      reader: headers,
      load: async () => ({ library: modules, failed: [], deps: depsOf([{ ...fx, bytes }]) }),
      brought: { runtime: 0x205, bytes: PACKAGE },
    }),
  ).rejects.toThrow(/services\/fx\.dks: not written/);
  assert.deepEqual(dev.files, before);
  expect(dev.seen.filter((c) => c === 'BEGIN')).toEqual([]);
});

test('the runtime and the service ABI that count are those of the package, not those INFO reports', async () => {
  const { dev, session, fx } = await rig();
  // INFO: runtime 0x205 and another service ABI, as the core of a flash answers before its package is written
  dev.imageId = '0102030405060708';
  dev.svcAbi = 0xbbbb;
  const other = needing('ext/other', ['fx']);
  headers.derive(other, other, { runtime: 0x300 });
  dev.files.set('modules/machine/ext-other.dkm', other);
  const r = await updateCardFiles({
    session,
    reader: headers,
    load: async () => ({ library: [], failed: [], deps: depsOf([{ ...fx, abi: 0xaaaa }]) }),
    brought: { runtime: 0x300, bytes: PACKAGE },
  });
  assert.deepEqual(r.written, ['services/fx.dks']);
  // the other author's module loads on the package: left, not reported. The digikit modules have no build here
  assert.deepEqual(cardUpdateLines(r), [
    'Card files updated: 1.',
    'Not updated: digikit/one (no build for this version), digikit/two (no build for this version).',
  ]);
});
