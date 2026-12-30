// An install holds the card only for the device transfer (packages/workbench-core/src/transfer/transfer-backend.ts): the compile, held back here by the
// library's read, is outside it.
import { fileHashHex } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { expect, test, vi } from 'vitest';
import { CancelledError, isCancelled } from '../src/modules/backend.ts';
import { fakeDkm } from '../src/target-ops/fake-store.ts';
import { createFakeSessions, createFakeTransferApp } from '../src/transfer/fake-app.ts';

function setup() {
  const card = fakeDkm({ name: 'test/card' });
  const session = {
    info: async () => ({
      port: 'dn2',
      runtime: 0x001f00,
      free_bytes: 4096,
      caps: (1 << CAP.FOLDERS) | (1 << CAP.READ),
      card_read_only: false,
      svc_abi: null,
      fw_id: null,
    }),
    rpc: async () => new Uint8Array(),
    list: async () => [{ path: 'modules/tools/test-card.dkm', size: card.length, hash: fileHashHex(card) }],
    header: vi.fn(async () => card),
    put: vi.fn(async () => {}),
  };
  let compiled!: () => void;
  const built = new Promise<void>((r) => (compiled = r));
  const read = vi.fn(async () => (await built, fakeDkm({ name: 'a/x' })));
  const app = createFakeTransferApp({
    sessions: createFakeSessions(() => session),
    env: {
      library: {
        scan: async () => [
          {
            path: 'modules/x.dkm',
            size: 0,
            uncompiled: { id: 'a/x', version: '1', group: 'Tools' as const, needs: [], requires: [] },
          },
        ],
        read,
      },
    },
  });
  return { app, session, read, compiled };
}

test('during the compile the device is read, and the card is written only after it', async () => {
  const { app, session, read, compiled } = setup();
  const install = app.backend.install(['a/x'], () => {});
  await vi.waitFor(() => expect(read).toHaveBeenCalled());
  await app.backend.readDevice();
  expect(session.header).toHaveBeenCalled();
  expect(session.put).not.toHaveBeenCalled();
  compiled();
  await install;
  expect(session.put).toHaveBeenCalledOnce();
});

test('the events say compile, then connecting, then upload', async () => {
  const { app, compiled } = setup();
  const events: string[] = [];
  const install = app.backend.install(['a/x'], (e) => events.push(e.event));
  compiled();
  await install;
  expect(events.filter((e) => ['build', 'compiled', 'upload'].includes(e))).toEqual(['build', 'compiled', 'upload']);
});

test('a cancel during the compile uploads nothing', async () => {
  const { app, session, read, compiled } = setup();
  const stop = new AbortController();
  const install = app.backend.install(['a/x'], () => {}, undefined, stop.signal);
  await vi.waitFor(() => expect(read).toHaveBeenCalled());
  stop.abort(new CancelledError('Cancelled'));
  // the fake library does not heed the signal: its compile ends, and nothing goes on
  compiled();
  await expect(install).rejects.toSatisfy(isCancelled);
  expect(session.put).not.toHaveBeenCalled();
});

test('a cancel while a read holds the card uploads nothing', async () => {
  const { app, session, compiled } = setup();
  let release!: () => void;
  const held = new Promise<void>((r) => (release = r));
  const card = fakeDkm({ name: 'test/card' });
  session.header.mockImplementation(async () => (await held, card));
  const read = app.backend.readDevice();
  await vi.waitFor(() => expect(session.header).toHaveBeenCalled());
  const stop = new AbortController();
  let atCard!: () => void;
  const reached = new Promise<void>((r) => (atCard = r));
  const install = app.backend.install(['a/x'], (e) => e.event === 'compiled' && atCard(), undefined, stop.signal);
  compiled();
  await reached;
  stop.abort(new CancelledError('Cancelled'));
  release();
  await expect(install).rejects.toSatisfy(isCancelled);
  await read;
  expect(session.put).not.toHaveBeenCalled();
});

test('a target that changes during the compile gets nothing written', async () => {
  const { app, session, read, compiled } = setup();
  const install = app.backend.install(['a/x'], () => {});
  await vi.waitFor(() => expect(read).toHaveBeenCalled());
  app.target.startOn({ kind: 'midi', port: 'other' });
  compiled();
  await expect(install).rejects.toThrow('target changed');
  expect(session.put).not.toHaveBeenCalled();
});
