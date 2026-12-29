// A dropped device read is no failure; a request that fails still is (packages/workbench-core/src/modules/device-listing.ts).
import assert from 'node:assert/strict';
import { test, vi } from 'vitest';
import { DkError, fileHashHex, type DkSession } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { createDeviceReader } from '../src/modules/device-listing.ts';
import { fakeDkm } from '../src/target-ops/fake-store.ts';
import { emptyDeviceSession } from '../src/transfer/fake-app.ts';

const card = fakeDkm({ name: 'test/card' });
const file = { path: 'modules/tools/test-card.dkm', size: card.length, hash: fileHashHex(card) };

/** A device with one card file whose header read the test answers. */
function heldHeader() {
  let answer!: (bytes: Uint8Array) => void;
  let fail!: (e: Error) => void;
  const header = vi.fn(() => new Promise<Uint8Array>((r, j) => ((answer = r), (fail = j))));
  const empty = emptyDeviceSession();
  const session = {
    ...empty,
    info: async () => ({ ...(await empty.info()), caps: (1 << CAP.FOLDERS) | (1 << CAP.READ) }),
    list: async () => [file],
    header,
  } as unknown as DkSession;
  return { session, header, answer: () => answer(card), fail: (e: Error) => fail(e) };
}

test.each(['a late reply', 'a timeout'])('after a drop with a header in flight, %s publishes nothing', async (how) => {
  const device = heldHeader();
  const reader = createDeviceReader();
  const show = vi.fn();
  const read = reader.read(device.session, { show });
  await vi.waitFor(() => assert.equal(device.header.mock.calls.length, 1));
  const shown = show.mock.calls.length;
  reader.drop();
  if (how === 'a timeout') device.fail(new DkError({ error: 'no reply', kind: 'timeout' }));
  else device.answer();
  assert.equal(await read, undefined);
  assert.equal(show.mock.calls.length, shown);
});

test('a read started after a drop gives its rows; the old one publishes nothing when its header arrives', async () => {
  const device = heldHeader();
  let answerOld!: (bytes: Uint8Array) => void;
  device.header
    .mockImplementationOnce(() => new Promise<Uint8Array>((r) => (answerOld = r)))
    .mockImplementation(async () => card);
  const reader = createDeviceReader();
  const show = vi.fn();
  const old = reader.read(device.session, { target: 'device', show });
  await vi.waitFor(() => assert.equal(device.header.mock.calls.length, 1));
  const shown = show.mock.calls.length;
  reader.drop();
  const next = reader.read(device.session, { target: 'device' });
  answerOld(card);
  assert.equal(await old, undefined);
  assert.equal(show.mock.calls.length, shown);
  assert.deepEqual(
    (await next)?.card.map((c) => c.path),
    [file.path],
  );
});

test('a write during a header read lists the device once more', async () => {
  const device = heldHeader();
  const list = vi.spyOn(device.session, 'list');
  const reader = createDeviceReader();
  const read = reader.read(device.session);
  await vi.waitFor(() => assert.equal(device.header.mock.calls.length, 1));
  const other = { ...file, path: 'modules/tools/test-other.dkm' };
  const write = reader.write(async () => void list.mockResolvedValue([file, other]));
  device.header.mockImplementation(async () => card);
  device.answer();
  await write;
  assert.deepEqual(
    (await read)?.card.map((c) => c.path),
    [file.path, other.path],
  );
  assert.equal(list.mock.calls.length, 2);
});

test('a read dropped while a write holds it back ends without an error', async () => {
  const reader = createDeviceReader();
  let release!: () => void;
  const write = reader.write(() => new Promise<void>((r) => (release = r)));
  const read = reader.read(emptyDeviceSession());
  reader.drop();
  assert.equal(await read, undefined);
  release();
  await write;
});

test('a read that times out without a drop fails', async () => {
  const session = {
    ...emptyDeviceSession(),
    list: async () => {
      throw new Error('no reply');
    },
  } as unknown as DkSession;
  await assert.rejects(createDeviceReader().read(session), /no reply/);
});
