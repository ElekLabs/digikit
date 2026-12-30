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
    ['digikit/pluck', 'digikit/shot'].map(
      async (id) => (await installableModule(headers, needing(id, ['fx']), needsOf))!,
    ),
  );
  dev.files.set('digikit/system.dksp', OLD_PACKAGE);
  dev.files.set('services/fx.dks', dkm('svc/fx', { size: 640 }));
  for (const [i, m] of modules.entries())
    dev.files.set(m.path, dkm(m.id, { machine: 1, version: 0x000101, salt: 3 + i }));
  dev.selection = modules.map((m) => m.path);
  const session = new DkSession(dev, { timeoutMs: 20, retries: 1 });
  const run = (emit?: (e: { event: string }) => void) =>
    updateCardFiles({
      session,
      reader: headers,
      load: async () => ({ library: modules, failed: [], deps: depsOf([fx]) }),
      brought: { runtime: 0x205, bytes: PACKAGE },
      ...(emit ? { emit } : {}),
    });
  const want = new Map([['services/fx.dks', fx.bytes], ...modules.map((m) => [m.path, m.bytes] as const)]);
  const current = () => [...want].filter(([p, bytes]) => Buffer.from(dev.files.get(p)!).equals(Buffer.from(bytes)));
  return { dev, session, run, want, current };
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
