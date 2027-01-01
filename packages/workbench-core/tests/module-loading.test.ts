import { DkError, fileHashHex } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { expect, test, vi } from 'vitest';
import type { NeedsLike } from '../src/modules/dkneeds.ts';
import { FakeHeaders } from '../src/modules/fake-headers.ts';
import { nameHash } from '../src/modules/services.ts';
import { fakeDkm } from '../src/target-ops/fake-store.ts';
import { createFakeSessions, createFakeTransferApp, type FakeTransferApp } from '../src/transfer/fake-app.ts';
import { readTransfer } from '../src/transfer/read-transfer.ts';
import { deviceGroups } from '../src/transfer/transfer-core.ts';

const info = {
  port: 'dn2',
  runtime: 0x001f00,
  free_bytes: 4096,
  caps: (1 << CAP.FOLDERS) | (1 << CAP.READ),
  card_read_only: false,
  svc_abi: null,
  fw_id: null,
};
const cardBytes = fakeDkm({ name: 'test/card' });
const PATH = 'modules/tools/test-card.dkm';

/** A device with one card file and a library of one source module. */
function setup(needs?: () => Promise<NeedsLike>, deviceName?: (device: string) => Promise<string>) {
  const session = {
    info: vi.fn(async () => info),
    rpc: async () => new Uint8Array(),
    list: vi.fn(async () => [{ path: PATH, size: cardBytes.length, hash: fileHashHex(cardBytes) }]),
    header: vi.fn(async (_path: string) => cardBytes),
    read: vi.fn(async () => ({ size: cardBytes.length, bytes: cardBytes })),
    delete: vi.fn(),
    put: vi.fn(async (_path: string, _bytes: Uint8Array) => {}),
  };
  const libraryRead = vi.fn(async () => new Uint8Array());
  const scan = vi.fn(async (_device: string) => [
    {
      path: 'modules/x.dkm',
      size: 0,
      uncompiled: { id: 'a/x', version: '1', group: 'Tools' as const, needs: [], requires: [] },
    },
  ]);
  const app = createFakeTransferApp({
    sessions: createFakeSessions(() => session),
    env: { library: { scan, read: libraryRead }, ...(deviceName ? { deviceName } : {}) },
    ...(needs ? { needs } : {}),
  });
  app.state.setBrowseDevice('dn2');
  return { app, session, scan, libraryRead };
}

const ids = (app: FakeTransferApp) => app.state.lastView()?.modules.map((r) => r.id);
const refused = () => Promise.reject(new Error('patchkit.wasm refused'));

test('device rows show while the library is pending, and a library arriving later fills in its rows', async () => {
  const { app, scan } = setup();
  let release!: () => void;
  const held = new Promise<void>((r) => (release = r));
  const files = scan.getMockImplementation()!;
  scan.mockImplementation(async (device) => (await held, files(device)));
  await readTransfer(app);
  expect(app.state.lastView()).toMatchObject({ library_unknown: true, card_only: [{ card_path: PATH }] });
  expect(app.state.lastView()?.card_only[0]?.not_in_library).toBeUndefined();
  expect(app.state.browsing()).toBe(false);
  release();
  await vi.waitFor(() => expect(ids(app)).toEqual(['a/x']));
  expect(app.state.lastView()?.library_unknown).toBeUndefined();
});

test('rows appear before the header reads finish', async () => {
  const { app, session } = setup();
  let answer!: (bytes: Uint8Array<ArrayBuffer>) => void;
  session.header.mockReturnValue(new Promise((r) => (answer = r)));
  const read = readTransfer(app);
  await vi.waitFor(() => expect(session.header).toHaveBeenCalled());
  expect(app.state.lastView()?.card_only).toMatchObject([
    { card_path: PATH, file_size: cardBytes.length, unread: true },
  ]);
  expect(app.state.lastView()?.card_only[0]?.not_in_library).toBeUndefined();
  answer(cardBytes as Uint8Array<ArrayBuffer>);
  await read;
  await vi.waitFor(() => expect(app.state.lastView()?.card_only[0]?.name).toBe('test/card'));
});

test('a reader that fails leaves the device rows in the neutral group, with the error on the library side', async () => {
  const { app } = setup(refused);
  await readTransfer(app);
  await vi.waitFor(() =>
    expect(app.libraryReader.state()).toMatchObject({ state: 'failed', error: 'patchkit.wasm refused' }),
  );
  expect(app.state.error()).toBe('');
  expect(deviceGroups(app.state.lastView()!, undefined).map((g) => [g.group, g.rows.map((r) => r.name)])).toEqual([
    ['On device', ['test-card']],
  ]);
});

test('a device failure leaves the library listed', async () => {
  const { app, session } = setup();
  session.info.mockRejectedValue(new Error('device unavailable'));
  await expect(readTransfer(app)).rejects.toThrow('device unavailable');
  await vi.waitFor(() => expect(ids(app)).toEqual(['a/x']));
  expect(app.state.browsing()).toBe(true);
});

test('an unchanged header is read once, a changed one once more', async () => {
  const { app, session } = setup();
  await app.backend.readDevice();
  await app.backend.readDevice();
  expect(session.header).toHaveBeenCalledTimes(1);
  session.list.mockResolvedValue([{ path: PATH, size: cardBytes.length, hash: 'ab'.repeat(32) }]);
  await app.backend.readDevice();
  await app.backend.readDevice();
  expect(session.header).toHaveBeenCalledTimes(2);
});

test('a header that arrives after a target switch is dropped', async () => {
  const { app, session } = setup();
  let answer!: (bytes: Uint8Array<ArrayBuffer>) => void;
  session.header.mockReturnValueOnce(new Promise((r) => (answer = r)));
  const read = app.backend.readDevice();
  await vi.waitFor(() => expect(session.header).toHaveBeenCalled());
  app.target.startOn({ kind: 'midi', port: 'other' });
  answer(cardBytes as Uint8Array<ArrayBuffer>);
  await expect(read).resolves.toBeUndefined();
});

const entry = (path: string, bytes: Uint8Array) => ({ path, size: bytes.length, hash: fileHashHex(bytes) });

test('the library appears before the device answers, and is read once', async () => {
  const { app, session, scan } = setup();
  let answer!: (i: typeof info) => void;
  session.info.mockReturnValueOnce(new Promise((r) => (answer = r)));
  const read = readTransfer(app);
  await vi.waitFor(() => expect(ids(app)).toEqual(['a/x']));
  answer(info);
  await read;
  expect(scan.mock.calls).toEqual([['dn2']]);
});

test('a different connected device uses its own library', async () => {
  const { app, scan } = setup();
  app.state.setBrowseDevice('digitakt2');
  await readTransfer(app);
  await vi.waitFor(() => expect(ids(app)).toEqual(['a/x']));
  expect(app.state.lastView()?.device).toBe('dn2');
  expect(scan.mock.calls).toEqual([['digitakt2'], ['dn2']]);
});

test('a service is not called missing while its header is unread', async () => {
  const service = fakeDkm({ name: 'fx', role: 1 });
  const headers = new FakeHeaders(true);
  headers.add(cardBytes, { table: { needs: [[nameHash('fx'), 1, true]] } });
  headers.add(service, { role: 1, table: { provides: [[nameHash('fx'), 1]] } });
  const { app, session } = setup(async () => ({
    read: () => ({ error: 'stub needs reader' }),
    of: () => null,
    fit: () => ({ each: [], set: null, line: '' }),
    keys: () => ({ repeat: null, shared: null, missing: null }),
    header: (bytes) => headers.header(bytes),
  }));
  session.list.mockResolvedValue([entry(PATH, cardBytes), entry('services/fx.dks', service)]);
  let answer: ((bytes: Uint8Array) => void) | undefined;
  session.header.mockImplementation((path) =>
    path === PATH ? Promise.resolve(cardBytes) : new Promise((r) => (answer = r as typeof answer)),
  );
  const read = readTransfer(app);
  await vi.waitFor(() => expect(answer).toBeDefined());
  await vi.waitFor(() => expect(app.state.lastView()?.card_only[0]?.name).toBe('test/card'));
  expect(app.state.lastView()?.card_only[0]?.card_services).toBeUndefined();
  answer!(service);
  await read;
  expect(app.state.lastView()?.card_only[0]?.card_services).toMatchObject([{ state: 'on device' }]);
});

test('a header that gets no answer keeps the rows, is shown, and is not asked again by itself', async () => {
  const { app, session } = setup();
  session.list.mockResolvedValue([entry(PATH, cardBytes), entry('modules/tools/b.dkm', cardBytes)]);
  session.header.mockRejectedValue(new DkError({ error: 'no reply', kind: 'timeout' }));
  await readTransfer(app);
  expect(app.state.lastView()).toMatchObject({ read_error: 'no reply', facts_pending: true });
  expect(app.state.lastView()?.card_only).toHaveLength(2);
  expect(app.state.halted()).toBe(true);
  expect(session.header).toHaveBeenCalledTimes(1);
});

test('a direct install during the header reads writes only after the header read in flight has answered', async () => {
  const { app, session, libraryRead } = setup();
  libraryRead.mockResolvedValue(fakeDkm({ name: 'a/x' }) as Uint8Array<ArrayBuffer>);
  let answer!: (bytes: Uint8Array<ArrayBuffer>) => void;
  session.header.mockReturnValueOnce(new Promise((r) => (answer = r)));
  const read = readTransfer(app);
  await vi.waitFor(() => expect(session.header).toHaveBeenCalled());
  const install = app.backend.install(['a/x'], () => {});
  await vi.waitFor(() => expect(libraryRead).toHaveBeenCalled());
  expect(session.put).not.toHaveBeenCalled();
  answer(cardBytes as Uint8Array<ArrayBuffer>);
  await Promise.all([install, read]);
  expect(session.put).toHaveBeenCalledOnce();
});

test('a header read goes on while the card step waits to try again, and the device is listed once more at the end', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  const service = fakeDkm({ name: 'fx', role: 1 });
  const headers = new FakeHeaders(true);
  headers.add(service, { role: 1, table: { provides: [[nameHash('fx'), 1]] } });
  const files = ['a', 'b', 'c'].map((n) => entry(`modules/tools/${n}.dkm`, cardBytes));
  let failing = true;
  let listFailed!: () => void;
  const failed = new Promise<void>((r) => (listFailed = r));
  // the page's read lists the whole store; the card step lists by folder, and finds nothing there
  const list = vi.fn(async (prefix?: string) => {
    if (!prefix) return files;
    if (failing) {
      failing = false;
      listFailed();
      throw new DkError({ error: 'card busy', kind: 'device', status: 'E_BUSY' });
    }
    return [];
  });
  const held: ((bytes: Uint8Array) => void)[] = [];
  /** `asked[n]` resolves when the n-th header is asked for. */
  const ask: (() => void)[] = [];
  const asked = files.map(() => new Promise<void>((r) => ask.push(r)));
  const header = vi.fn(
    () =>
      new Promise<Uint8Array>((r) => {
        held.push(r);
        ask[held.length - 1]?.();
      }),
  );
  const app = createFakeTransferApp({
    sessions: createFakeSessions(() => ({ info: async () => info, rpc: async () => new Uint8Array(), list, header })),
    env: { library: { scan: async () => [{ path: 'fx.dks', size: service.length }], read: async () => service } },
    needs: async () => ({
      read: () => ({ error: 'stub needs reader' }),
      of: () => null,
      fit: () => ({ each: [], set: null, line: '' }),
      keys: () => ({ repeat: null, shared: null, missing: null }),
      header: (bytes) => headers.header(bytes),
    }),
  });
  const flush = () => vi.advanceTimersByTimeAsync(0);
  const lists = () => list.mock.calls.filter(([prefix]) => !prefix).length;
  try {
    const read = app.backend.readDevice();
    await asked[0];
    const refresh = app.backend.updateCardFiles(undefined, () => {});
    // no fake is called when the refresh starts to wait for the header in flight
    await flush();
    held[0]!(cardBytes);
    await failed;
    await asked[1]; // the first attempt failed, and the reads go on during its pause
    await vi.advanceTimersByTimeAsync(2000);
    held[1]!(cardBytes);
    await refresh;
    await asked[2];
    held[2]!(cardBytes);
    await read;
    expect(lists()).toBe(2);
  } finally {
    vi.useRealTimers();
  }
});

test('a disconnect during the name lookup leaves no device info', async () => {
  let calls = 0;
  let answer: ((name: string) => void) | undefined;
  // the first lookup is the session's opening, the second the read's device line
  const { app } = setup(undefined, async (device) =>
    ++calls === 1 ? device : new Promise<string>((r) => (answer = r)),
  );
  const read = readTransfer(app);
  await vi.waitFor(() => expect(answer).toBeDefined());
  app.connection.noteConnection({ type: 'closed' });
  answer!('late');
  await read;
  expect(app.state.deviceInfo()).toBeUndefined();
  expect(app.state.browsing()).toBe(true);
});

test('delete without a reader sends no delete', async () => {
  const { app, session } = setup(refused);
  await expect(app.backend.remove([PATH], () => {})).rejects.toThrow('patchkit.wasm refused');
  expect(session.delete).not.toHaveBeenCalled();
});
