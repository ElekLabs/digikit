// The pure TypeScript protocol client (`DkSession`, dkupload-core.ts) and the Transfer logic (dktransfer.ts) against a fake device that
// speaks the SysEx protocol of docs/design/digikit-upload.md byte for byte (framing included), as the Rust mock does for the wasm client.
// The fit rule is a stand-in here; the merged list with the real rule is dktransfer.wasm.test.ts.
import assert from 'node:assert/strict';
import {
  DkError,
  DkSession,
  E_CONTRACT,
  decode8in7,
  encode8in7,
  frame,
  parseReply,
  splitMessages,
  storeSpace,
  type DkTransport,
  concat,
  fileHashHex,
  hexOf,
  poolHash,
  poolOf,
} from '@digi/dk-session';
import { CAP, CMD } from '@digi/dk-session/gen_proto';
import type { Prepared } from '@digi/dk-session/dksample';
import type { TransferEvent } from '@digi/workbench-core/modules/transfer-types.ts';
import { openSamples } from '@digi/dk-session/samples';
import { test } from 'vitest';
import {
  PROGRESS_EVENTS,
  combineView,
  createDeviceReader,
  deleteFiles,
  install,
  libraryModule as anyModule,
  migrateModuleFolders,
  refreshServices,
  restartDevice,
  uploadProgress,
} from '@digi/workbench-core/modules/dktransfer.ts';
import { modulePath } from '@digi/workbench-core/modules/module-path.ts';
import { setFitReader } from '@digi/workbench-core/modules/fit.ts';
import { nameHash } from '@digi/workbench-core/modules/services.ts';
import {
  deletePaths,
  dependencyBadge,
  deviceGroups,
  installOutcome,
  localTags,
  onDevice,
  onDeviceWithPending,
  serviceRefusalText,
  startProgress,
  storageLine,
  DONE_ON_CARD,
} from '@digi/workbench-core/transfer/transfer-core.ts';
import { NOT_IN_LIBRARY, portLine, unusedServices } from '@digi/workbench-core/transfer/pane-groups.ts';
import { liveActions } from '@digi/workbench-core/transfer/live-ops.ts';
import { cardRows, updateStaleModules, type StaleBackend } from '@digi/workbench-core/transfer/stale-update.ts';
import { staleModules } from '@digi/workbench-core/modules/stale-modules.ts';
import { conflictText } from '@digi/workbench-core/modules/migration.ts';
import { mergeView } from '@digi/workbench-core/modules/transfer-view.ts';
import { libraryMarks } from '@digi/workbench-core/target-ops/store.ts';
import { parseSoftwareVersion } from '@digi/workbench-core/transfer/connection-core.ts';
import {
  MISFILED_IDS,
  MISFILED_MACHINES,
  MISFILED_TOOLS,
  misfiledCard,
  misfiledPath,
} from '@digi/test-support/card/misfiled-card';
import { FakeDevice } from '@digi/test-support/fakedevice';
import {
  FW,
  FW_OTHER,
  PORT_NEED,
  V1_0,
  depsOf,
  dkm,
  everythingFits,
  headers,
  installableModule as libraryModule,
  needing,
  needsOf,
  portFile,
  service,
  withTable,
} from './support/dkm.ts';

setFitReader(everythingFits);

const session = (dev: DkTransport, o: Partial<ConstructorParameters<typeof DkSession>[1]> = {}) =>
  new DkSession(dev, { timeoutMs: 20, retries: 1, ...o });

/** The page's list of one device: its listing, combined with the library. */
const buildView = async (
  s: DkSession,
  reader: Parameters<typeof combineView>[2],
  modules: Parameters<typeof install>[3],
  deps?: Parameters<typeof install>[5],
) => {
  const listing = (await createDeviceReader().read(s))!;
  return combineView(listing, { device: listing.info.port, modules, deps }, reader);
};

test('framing: the vectors of the spec, round trips, partial groups, message splitting', () => {
  // `80 01 02 03 04 05 06` packs to `40 00 01 02 03 04 05 06`; `FF` packs to `40 7F` (tests/digikit/test_dkupload.py has the same)
  assert.equal(
    hexOf(frame(CMD.DATA, 5, Uint8Array.from([0x80, 1, 2, 3, 4, 5, 6]))),
    'f07d646b0111054000010203040506f7',
  );
  assert.equal(hexOf(frame(CMD.INFO, 1, Uint8Array.of(0xff))).slice(14, -2), '407f');
  for (const n of [0, 1, 6, 7, 8, 13, 14, 15, 100]) {
    const b = Uint8Array.from({ length: n }, (_, i) => (i * 97 + 13) & 255);
    assert.deepEqual(decode8in7(encode8in7(b)), b, `${n} bytes`);
  }
  const reply = concat(
    [0xf0, 0x7d, 0x64, 0x6b, 1, CMD.DELETE | 0x40, 9],
    encode8in7(Uint8Array.of(0xc5, 0x12, 0x80)),
    [0xf7],
  );
  const r = parseReply(reply)!;
  assert.deepEqual([r.cmd, r.seq, r.status, [...r.body]], [CMD.DELETE, 9, -59, [0x12, 0x80]]);
  assert.equal(parseReply(frame(CMD.INFO, 1)), null); // a request is not a reply
  assert.equal(parseReply(Uint8Array.from([0xf0, 0, 0x20, 0x3c, 0x10, 0, 1, 0, 0xf7])), null); // the stock MidiRpc
  const s = splitMessages(Uint8Array.from([0x90, 1, 2, 0xf0, 1, 0xf7, 0xf0, 2, 3]));
  assert.deepEqual(
    s.messages.map((m) => [...m]),
    [[0xf0, 1, 0xf7]],
  );
  assert.deepEqual([...s.rest], [0xf0, 2, 3]);
});

test('session: a runtime without the file hash capability is refused at once, before any file command', async () => {
  const dev = new FakeDevice();
  dev.caps = Object.values(CAP).reduce((a: number, bit) => (bit === CAP.FILEHASH ? a : a | (1 << bit)), 0);
  const s = session(dev);
  const want = (e: unknown) =>
    e instanceof DkError && e.message === 'Update the firmware: this runtime uses the old store format';
  await assert.rejects(s.put('modules/a.dkm', dkm('x/0')), want);
  await assert.rejects(s.list(), want);
  await assert.rejects(s.verify('modules/a.dkm'), want);
  assert.equal(dev.files.size, 0);
});

test('session: info with caps, list in pages, modules, capacity, read, verify, select', async () => {
  const dev = new FakeDevice();
  for (const [i, n] of ['modules/a.dkm', 'modules/b.dkm', 'modules/c.dkm'].entries())
    dev.files.set(n, dkm(`x/${i}`, { salt: i }));
  dev.loaded = ['someone/machine'];
  const s = session(dev);
  const info = await s.info();
  assert.deepEqual(
    [info.port, info.runtime, info.max_chunk, info.safe_mode, info.card_read_only],
    ['dt2', 0x204, 32768, false, false],
  );
  assert.ok(info.caps !== null);
  assert.equal(info.image_id, null, 'a runtime before 0.5.2 sends no image id');
  dev.imageId = '281e6b9b1a0a9b83';
  assert.equal((await s.info()).image_id, '281e6b9b1a0a9b83');
  const ls = await s.list();
  assert.deepEqual(
    ls.map((e) => e.path),
    ['modules/a.dkm', 'modules/b.dkm', 'modules/c.dkm'],
  ); // three entries, two per page
  assert.equal(ls[0].hash, fileHashHex(dev.files.get('modules/a.dkm')!));
  assert.deepEqual(
    (await s.modules()).map((m) => [m.name, m.types, m.needs]),
    [['someone/machine', [17], 0x204]],
  );
  const pools = await s.capacity();
  const figures = (id: string) => {
    const p = poolOf(pools, id)!;
    return { limit: p.limit, used: p.used, largest: p.largest };
  };
  assert.deepEqual(figures('core.modules'), { limit: 64, used: 1, largest: 0 });
  assert.deepEqual(figures('core.arena'), { limit: 1000, used: 0, largest: 300 });
  assert.deepEqual(figures('core.dsp_area'), { limit: 1000, used: 0, largest: 50 });
  const h = await s.header('modules/b.dkm');
  assert.equal(h.length, 0xa0);
  assert.deepEqual(h, dev.files.get('modules/b.dkm')!.subarray(0, 0xa0));
  assert.equal(await s.verify('modules/b.dkm'), fileHashHex(dev.files.get('modules/b.dkm')!));
  await s.select(['modules/a.dkm', 'modules/c.dkm']);
  assert.deepEqual(dev.selection, ['modules/a.dkm', 'modules/c.dkm']);
  await assert.rejects(s.verify('modules/none.dkm'), (e) => e instanceof DkError && e.status === 'E_NOFILE');
  await assert.rejects(s.select(Array(65).fill('modules/x.dkm')), /at most 64/);
});

test('session: a timeout sends the request again; upload in chunks with progress, a repeated DATA, E_HASH', async () => {
  const dev = new FakeDevice();
  // the first request gets no answer: sent again with a new seq
  dev.silent = 1;
  const s = session(dev, { chunk: 512 });
  assert.equal((await s.info()).port, 'dt2');
  await assert.rejects(
    session(Object.assign(new FakeDevice(), { silent: 9 })).info(),
    (e) => e instanceof DkError && e.kind === 'timeout',
  );
  const data = dkm('x/big', { size: 2000 });
  const seen: number[][] = [];
  await s.put('modules/big.dkm', data, (sent, total) => seen.push([sent, total]));
  assert.deepEqual(seen, [
    [512, 2000],
    [1024, 2000],
    [1536, 2000],
    [2000, 2000],
  ]);
  assert.deepEqual(dev.files.get('modules/big.dkm'), data);
  // a file that is not what BEGIN promised: the device says E_HASH (a repeated chunk would be answered ok)
  const bad = new Uint8Array(1000).fill(7);
  const dev2 = new FakeDevice();
  const orig = dev2.handle.bind(dev2);
  dev2.handle = (cmd, seq, body) => {
    if (cmd === CMD.DATA && new DataView(body.buffer, body.byteOffset).getUint32(0) === 0)
      body = concat(body.subarray(0, 4), new Uint8Array(512).fill(9));
    return orig(cmd, seq, body);
  };
  await assert.rejects(
    session(dev2, { chunk: 512 }).put('modules/bad.dkm', bad),
    (e) => e instanceof DkError && e.status === 'E_HASH',
  );
  assert.equal(dev2.files.size, 0);
  assert.ok(dev2.seen.includes('ABORT')); // after an error the upload is dropped
});

test('restart: a changed boot report ends the wait only once no module of the new boot is still loading', async () => {
  const dev = new FakeDevice();
  dev.bootReports = true;
  dev.bootResults = [0, 0];
  const boot = dev.boot.bind(dev);
  dev.boot = () => {
    boot();
    dev.bootResults = [0, 1]; // the new boot: its second module answers LOADING first
  };
  let now = 0;
  let loadingDone = false;
  let pausesAfterBoot = 0;
  const clock = {
    now: async () => now,
    pause: async (ms: number) => {
      now += ms;
      if (dev.boots > 1 && ++pausesAfterBoot === 3) {
        dev.bootResults = [0, 0]; // the final result replaces LOADING
        loadingDone = true;
      }
    },
    pollMs: 500,
  };
  const s = session(dev, { timeoutMs: 5, retries: 0, clock });
  const before = (await s.info()).boot;
  await s.restart();
  await s.waitForBoot(60_000, { requireBootEvidence: true, bootBefore: before, until: 'ready' });
  assert.ok(loadingDone, 'the wait did not end while a module was loading');
});

test('buildView reads the device: INFO, LIST, MODULES, CAPACITY and the headers of the card-only files by READ', async () => {
  const dev = new FakeDevice();
  const mach = dkm('someone/machine', { machine: 1, dsp: 64, size: 900 });
  const lib = (await libraryModule(headers, mach, needsOf))!;
  dev.files.set(lib.path, mach);
  dev.files.set('modules/other.dkm', dkm('someone/effect', { fx: 1, size: 700 }));
  dev.loaded = ['someone/machine'];
  const view = await buildView(session(dev), headers, [lib]);
  assert.deepEqual(
    [view.device, view.runtime, view.free_bytes, view.loaded],
    ['dt2', '0.2.4', 1 << 20, ['someone/machine']],
  );
  assert.equal(view.modules[0].on_card, 'yes');
  assert.deepEqual([view.card_only[0].group, view.card_only[0].version], ['Effects', '0.1.2']);
  assert.ok(dev.seen.includes('READ') && dev.seen.includes('MODULES') && dev.seen.includes('CAPACITY'));
});

test('buildView sends one LIST of the store per read, with and without FOLDERS; the usage comes from it', async () => {
  const mach = dkm('someone/machine', { machine: 1, dsp: 64, size: 900 });
  const lib = [(await libraryModule(headers, mach, needsOf))!];
  for (const folders of [true, false]) {
    const dev = new FakeDevice();
    dev.pageSize = 100; // one reply holds the whole listing
    dev.files.set(modulePath('someone/machine', 'Machines'), mach);
    dev.files.set('services/fx.dks', new Uint8Array(300).fill(1));
    dev.files.set('samples/01', new Uint8Array(3000).fill(7));
    if (!folders) dev.caps = Object.values(CAP).reduce((a: number, bit) => a | (1 << bit), 0) & ~(1 << CAP.FOLDERS);
    const view = await buildView(session(dev), headers, lib);
    assert.equal(dev.seen.filter((c) => c === 'LIST').length, 1, folders ? 'FOLDERS' : 'no FOLDERS');
    assert.deepEqual(
      view.usage?.used.map((u) => [u.key, u.bytes]),
      [
        ['modules', 900],
        ['services', 300],
        ['samples', 3000],
      ],
    );
  }
});

test('a card-only module without the header table of this runtime says it was built for an older runtime', async () => {
  const dev = new FakeDevice();
  // a file the decoder finds no table of this runtime in: the packers before version 4 wrote 1 to 3
  const old = dkm('someone/old', { machine: 1, size: 900, tableVersion: 3 });
  dev.files.set('modules/old.dkm', old);
  dev.files.set('modules/new.dkm', dkm('someone/new', { machine: 1, size: 900 }));
  const view = await buildView(session(dev), headers, []);
  const by = Object.fromEntries(view.card_only.map((r) => [r.card_path!, r]));
  assert.deepEqual(by['modules/old.dkm'].warnings, ['module built for an older runtime: rebuild it']);
  assert.equal(by['modules/new.dkm'].warnings, undefined);
});

test('Modules mode lists the modules/ folder only: the samples/ of a version 3 store stay out (with and without FOLDERS)', async () => {
  const mach = dkm('someone/machine', { machine: 1, dsp: 64, size: 900 });
  const withSamples = () => {
    const dev = new FakeDevice();
    dev.files.set(modulePath('someone/machine', 'Machines'), mach);
    dev.files.set('modules/other.dkm', dkm('someone/effect', { fx: 1, size: 700 }));
    dev.files.set('samples/01', new Uint8Array(3000).fill(7));
    dev.files.set('samples/ff_ht_bass_drop_A#', new Uint8Array(500).fill(9));
    dev.files.set('samples/Drums/kick.wav', new Uint8Array(400).fill(3));
    dev.dirs.add('samples/empty');
    return dev;
  };
  const lib = [(await libraryModule(headers, mach, needsOf))!];
  const rows = (v: { modules: object[]; card_only: object[] }) =>
    [...v.modules, ...v.card_only]
      .map((r) => (r as { card_path?: string; id: string }).card_path ?? (r as { id: string }).id)
      .toSorted();
  // FOLDERS: the device filters by the LIST prefix, and the host does not read the other files' headers
  const dev = withSamples();
  const view = await buildView(session(dev), headers, lib);
  assert.deepEqual(rows(view), ['modules/other.dkm', modulePath('someone/machine', 'Machines')].toSorted());
  assert.deepEqual(
    view.card_only.map((r) => r.name),
    ['someone/effect'],
  );
  // a runtime without FOLDERS answers every entry to a LIST: the host filters
  const old = withSamples();
  old.caps = Object.values(CAP).reduce((a: number, bit) => a | (1 << bit), 0) & ~(1 << CAP.FOLDERS);
  assert.deepEqual(
    rows(await buildView(session(old), headers, lib)),
    ['modules/other.dkm', modulePath('someone/machine', 'Machines')].toSorted(),
  );
  // install compares with the modules/ entries too, and leaves the samples alone
  const events: TransferEvent[] = [];
  await install(session(dev), headers, ['someone/machine'], lib, (e) => events.push(e));
  assert.ok(events.some((e) => e.event === 'skip'));
  assert.equal(dev.files.size, 5);
});

test('free space above 4 GiB: INFO saturates at 2^32 - 1, CAPACITY core.store (KiB) does not, and the view uses it', async () => {
  const dev = new FakeDevice();
  dev.free = 0xffffffff; // what the runtime sends for a 19 GiB store
  dev.storeKib = 20_000_000; // 19 GiB: more than a u32 holds in bytes
  const s = session(dev);
  assert.equal((await s.info()).free_bytes, 4294967295);
  assert.deepEqual(poolOf(await s.capacity(), 'core.store'), {
    owner: poolHash('core'),
    name: poolHash('store'),
    limit: 20_000_000,
    used: 1024,
    largest: 0,
    limitKind: 2,
  });
  assert.deepEqual(await storeSpace(s), { free: (20_000_000 - 1024) * 1024, total: 20_000_000 * 1024 });
  const view = await buildView(s, headers, []);
  assert.equal(view.free_bytes, (20_000_000 - 1024) * 1024);
  assert.ok(view.free_bytes > 2 ** 32);
  // a runtime without the core.store pool (or without CAPACITY): INFO's bytes
  dev.storeKib = null;
  assert.deepEqual(await storeSpace(s), { free: 4294967295, total: null });
  assert.equal((await buildView(s, headers, [])).free_bytes, 4294967295);
});

test('LOADS version 2: a module the boot plan refused says what is full and is tagged refused', async () => {
  const dev = new FakeDevice();
  dev.files.set('modules/pluck.dkm', dkm('someone/pluck', { size: 900 }));
  // state REFUSED (2), result E_PLAN_FIT (-78), detail: the service and the pool that is short, by hash
  dev.loadFailures = [{ name: 'pluck.dkm', result: -78, state: 2, detail: [0x5e77, 0xb001] }];
  const s = session(dev);
  assert.deepEqual(await s.loadStates(), [
    { index: 0, name: 'pluck.dkm', state: 'REFUSED', result: -78, detail: [0x5e77, 0xb001] },
  ]);
  assert.deepEqual(await s.loadFailures(), [{ name: 'pluck.dkm', result: -78 }]);
  const row = (await buildView(s, headers, [])).card_only.find((r) => r.card_path === 'modules/pluck.dkm')!;
  assert.equal(
    row.not_loaded,
    'pluck refused: no room: pool 0xb001 of 0x5e77 is full (what is short is held by its owner)',
  );
  assert.equal(row.load_state, 'REFUSED');
});

test('LOADS: the view says why a selected module is not loaded (the file name the runtime kept, the module it needs)', async () => {
  const dev = new FakeDevice();
  dev.files.set('modules/usb-fast.dkm', dkm('digikit/usb-fast', { size: 900 }));
  dev.loadFailures = [{ name: 'usb-fast.dkm', result: -7, needs: 'usb-bulk' }];
  const s = session(dev);
  assert.deepEqual(await s.loadFailures(), [{ name: 'usb-fast.dkm', result: -7, needs: 'usb-bulk' }]);
  const row = (await buildView(s, headers, [])).card_only.find((r) => r.card_path === 'modules/usb-fast.dkm')!;
  assert.equal(
    row.not_loaded,
    'usb-fast not loaded: this firmware has no core/usb-bulk. Flash firmware from the Firmware page.',
  );
});

test('install: skip the same file hash, upload the rest with capped progress, VERIFY each, no SELECT', async () => {
  const dev = new FakeDevice();
  const mach = dkm('someone/machine', { machine: 1, size: 900 });
  const big = dkm('test/big', { size: 20000 });
  dev.files.set(modulePath('someone/machine', 'Machines'), mach); // already on the card
  const events: TransferEvent[] = [];
  const out = await install(
    session(dev, { chunk: 512 }),
    headers,
    ['someone/machine', 'test/big'],
    [(await libraryModule(headers, mach, needsOf))!, (await libraryModule(headers, big, needsOf))!],
    (e) => events.push(e),
  );
  assert.deepEqual(out, { uploaded: ['test/big'], onCard: ['someone/machine'], selected: [], restarted: false });
  assert.deepEqual(dev.files.get(modulePath('test/big', 'Tools')), big);
  assert.ok(!dev.seen.includes('SELECT') && !dev.seen.includes('RESTART'));
  assert.equal(dev.seen.filter((c) => c === 'VERIFY').length, 2);
  const kinds = events.map((e) => e.event);
  assert.deepEqual(kinds.slice(0, 4), ['start', 'upload', 'skip', 'verify']); // the skipped file jumps straight to its verify
  assert.equal(kinds.at(-1), 'done');
  assert.deepEqual(events.at(-1), { event: 'done', restarted: false, selected: [] });
  const prog = events.filter((e) => e.event === 'progress');
  assert.ok(prog.length > 1 && prog.length <= PROGRESS_EVENTS + 1, String(prog.length)); // 40 chunks, a few events
  const lastProgress = prog.at(-1);
  assert.ok(lastProgress);
  assert.deepEqual([lastProgress.sent, lastProgress.bytes], [20000, 20000]);
  assert.ok(prog.every((e) => e.id === 'test/big'));
  assert.deepEqual(
    events.filter((e) => e.event === 'verify').map((e) => e.ok),
    [true, true],
  );
  await assert.rejects(
    install(session(dev), headers, ['someone/none'], [(await libraryModule(headers, mach, needsOf))!]),
    /not a run-time module/,
  );
});

test('install: a key rule the new file breaks is a `keys` warning before the upload, and the upload goes on', async () => {
  const dev = new FakeDevice();
  const a = dkm('x/a', { machine: 1, size: 900 });
  const b = dkm('x/b', { machine: 1, size: 900, salt: 3 });
  const c = dkm('x/c', { machine: 1, size: 900, salt: 5 });
  const pathA = modulePath('x/a', 'Machines'); // modules/<kind>/<author>-<name>.dkm
  dev.files.set(pathA, a); // on the card already
  dev.files.set(modulePath('x/c', 'Machines'), c); // on the card, not in the selection
  dev.loadFailures = [{ name: pathA.split('/').pop()!, result: 0, state: 1 }]; // LOADS: the selection holds a
  // the Rust rules run in dkneeds.wasm.test.ts; here a reader that finds one shared key with any other file
  setFitReader({
    ...everythingFits,
    keys: (_bytes, other) => ({ repeat: null, shared: other ? { kind: 2, key: 0x00a10100 } : null, missing: null }),
  });
  try {
    const events: TransferEvent[] = [];
    const out = await install(
      session(dev),
      headers,
      ['x/b'],
      [
        (await libraryModule(headers, a, needsOf))!,
        (await libraryModule(headers, b, needsOf))!,
        (await libraryModule(headers, c, needsOf))!,
      ],
      (e) => events.push(e),
    );
    assert.deepEqual(out.uploaded, ['x/b']);
    const keys = events.filter((e) => e.event === 'keys');
    assert.deepEqual(
      keys.map((e) => [e.id, e.text]),
      [['x/b', 'b and a both have the machine key 0x00a10100: the second is refused at the next boot']],
    );
    assert.ok(events.findIndex((e) => e.event === 'keys') < events.findIndex((e) => e.event === 'upload'));
  } finally {
    setFitReader(everythingFits);
  }
});

test('install: a VERIFY that does not match is an error', async () => {
  const dev = new FakeDevice();
  dev.corrupt = true;
  const m = dkm('someone/machine', { machine: 1 });
  const events: TransferEvent[] = [];
  await assert.rejects(
    install(session(dev), headers, ['someone/machine'], [(await libraryModule(headers, m, needsOf))!], (e) =>
      events.push(e),
    ),
    /did not keep the file/,
  );
  assert.deepEqual(events.at(-1), {
    event: 'verify',
    id: 'someone/machine',
    path: modulePath('someone/machine', 'Machines'),
    ok: false,
  });
});

test('the upload progress callback: at most a tenth apart, always the last', () => {
  const ev: TransferEvent[] = [];
  const cb = uploadProgress((e) => ev.push(e), 'a/b', 700);
  cb(700, 700);
  assert.deepEqual(ev, [{ event: 'progress', id: 'a/b', sent: 700, bytes: 700 }]);
  const many: TransferEvent[] = [];
  const cb2 = uploadProgress((e) => many.push(e), 'a/c', 5);
  for (let n = 1; n <= 5; n++) cb2(n, 5);
  const lastMany = many.at(-1);
  assert.ok(lastMany);
  assert.equal(lastMany.sent, 5);
  assert.ok(many.length <= PROGRESS_EVENTS + 1);
});

test('delete: one DELETE per path, confirmed by LIST; a path that is not on the card sends nothing', async () => {
  const dev = new FakeDevice();
  for (const n of ['a', 'b', 'c']) dev.files.set(`modules/${n}.dkm`, dkm(`x/${n}`));
  const events: TransferEvent[] = [];
  const out = await deleteFiles(session(dev), headers, ['modules/a.dkm', 'modules/c.dkm', 'modules/a.dkm'], (e) =>
    events.push(e),
  );
  assert.deepEqual(out, { deleted: ['modules/a.dkm', 'modules/c.dkm'] }); // a repeated path is one DELETE
  assert.deepEqual([...dev.files.keys()], ['modules/b.dkm']);
  assert.equal(dev.seen.filter((c) => c === 'DELETE').length, 2);
  assert.ok(!dev.seen.includes('SELECT')); // the selection is the device's
  assert.deepEqual(
    events.map((e) => e.event),
    ['start', 'delete', 'delete', 'done'],
  );
  assert.deepEqual(events.at(-1), { event: 'done', deleted: ['modules/a.dkm', 'modules/c.dkm'] });
  const before = dev.seen.length;
  const dev2 = new FakeDevice();
  dev2.files.set('modules/a.dkm', dkm('x/a'));
  await assert.rejects(
    deleteFiles(session(dev2), headers, ['modules/a.dkm', 'modules/none.dkm']),
    /not on the card: modules\/none\.dkm/,
  );
  assert.ok(!dev2.seen.includes('DELETE'));
  assert.ok(before > 0);
  // the card keeps the file after DELETE: error
  const dev3 = new FakeDevice();
  dev3.files.set('modules/a.dkm', dkm('x/a'));
  const orig = dev3.handle.bind(dev3);
  dev3.handle = (cmd, seq, body) => (cmd === CMD.DELETE ? dev3.reply(cmd, seq, 0) : orig(cmd, seq, body));
  await assert.rejects(deleteFiles(session(dev3), headers, ['modules/a.dkm']), /still on the card after DELETE/);
});

// --- services: a .dks provides one service; a module or a service lists the services it needs in the NEEDS entry of its header table ---
/** A device that reports its firmware identity (INFO `fw_id`). */
function deviceOn(fw: string | null = FW): FakeDevice {
  const dev = new FakeDevice();
  dev.imageId = '1122334455667788';
  dev.svcAbi = 0;
  dev.fwId = fw;
  return dev;
}

test('install with services: a needed service is uploaded as built and verified before its module', async () => {
  const fx = service('fx');
  const dev = new FakeDevice();
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['fx']), needsOf))!;
  const events: TransferEvent[] = [];
  const out = await install(session(dev), headers, ['someone/pluck'], [pluck], (e) => events.push(e), depsOf([fx]));
  assert.deepEqual(out.uploaded, ['someone/pluck']);
  assert.deepEqual(dev.files.get('services/fx.dks'), fx.bytes, 'the service goes on the card as built');
  assert.deepEqual(dev.files.get(pluck.path), pluck.bytes);
  const uploads = events.filter((e) => e.event === 'upload').map((e) => [e.kind ?? 'module', e.path]);
  assert.deepEqual(uploads, [
    ['service', 'services/fx.dks'],
    ['module', pluck.path],
  ]);
  assert.ok(events.filter((e) => e.kind === 'service').every((e) => e.id === 'fx'));
  assert.deepEqual(
    events.filter((e) => e.event === 'verify').map((e) => [e.kind ?? 'module', e.ok]),
    [
      ['service', true],
      ['module', true],
    ],
  );
});

test('install with services: a service that needs the port file brings the port file of the device first', async () => {
  const lfo = service('lfo', PORT_NEED);
  const dev = deviceOn();
  const user = (await libraryModule(headers, needing('someone/mod', ['lfo']), needsOf))!;
  const matching = portFile('any-name');
  const other = portFile('dt-1.16', FW_OTHER);
  const events: TransferEvent[] = [];
  const out = await install(
    session(dev),
    headers,
    ['someone/mod'],
    [user],
    (e) => events.push(e),
    depsOf([lfo], { ports: [other, matching] }),
  );
  assert.deepEqual(out.uploaded, ['someone/mod']);
  assert.deepEqual(
    dev.files.get('ports/any-name.dkport'),
    matching.bytes,
    'the port file whose FW is the device`s, whatever its name',
  );
  assert.ok(!dev.files.has('ports/dt-1.16.dkport'), 'a port file of another firmware is not sent');
  assert.deepEqual(
    events.filter((e) => e.event === 'upload').map((e) => e.path),
    ['ports/any-name.dkport', 'services/lfo.dks', user.path],
  );
  // the port file on the card with the same bytes is not sent again
  const again: TransferEvent[] = [];
  await install(
    session(dev),
    headers,
    ['someone/mod'],
    [user],
    (e) => again.push(e),
    depsOf([lfo], { ports: [matching] }),
  );
  assert.ok(again.some((e) => e.event === 'skip' && e.kind === 'service' && e.id === 'any-name'));
});

test('install with services: no port file for the firmware refuses the module that needs one, the others install', async () => {
  const lfo = service('lfo', PORT_NEED);
  const fx = service('fx');
  const dev = deviceOn();
  const needsPort = (await libraryModule(headers, needing('someone/pluck', ['lfo']), needsOf))!;
  const plain = (await libraryModule(headers, needing('someone/shot', ['fx']), needsOf))!;
  const events: TransferEvent[] = [];
  const out = await install(
    session(dev),
    headers,
    ['someone/pluck', 'someone/shot'],
    [needsPort, plain],
    (e) => events.push(e),
    depsOf([lfo, fx], { ports: [portFile('other', FW_OTHER)] }),
  );
  const refusal = events.find((e) => e.event === 'refuse')?.refusal;
  assert.ok(refusal);
  assert.deepEqual([refusal.module, refusal.kind, refusal.fw], ['someone/pluck', 'no-port', FW]);
  assert.match(serviceRefusalText(refusal), /needs the port file for this firmware version/);
  assert.deepEqual(out.uploaded, ['someone/shot']);
  assert.ok(![...dev.files.keys()].some((k) => k.startsWith('ports/')), 'no port file was sent');
});

test('install with services: the same bytes on the card are not sent again', async () => {
  const fx = service('fx');
  const dev = new FakeDevice();
  dev.files.set('services/fx.dks', fx.bytes);
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['fx']), needsOf))!;
  const events: TransferEvent[] = [];
  await install(session(dev), headers, ['someone/pluck'], [pluck], (e) => events.push(e), depsOf([fx]));
  assert.ok(events.some((e) => e.event === 'skip' && e.kind === 'service'));
  assert.ok(!events.some((e) => e.event === 'progress' && e.kind === 'service'));
  // the card's LIST holds the hash of the file it keeps (uploadProviders): nothing is sent and nothing is verified
  assert.ok(!events.some((e) => e.event === 'verify' && e.kind === 'service'));
});

test('install with services: a module the services cannot serve is named and skipped, the other ticked module installs', async () => {
  const fx = service('fx');
  const dev = new FakeDevice();
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['ghost']), needsOf))!;
  const shot = (await libraryModule(headers, needing('someone/shot', ['fx']), needsOf))!;
  const events: TransferEvent[] = [];
  const out = await install(
    session(dev),
    headers,
    ['someone/pluck', 'someone/shot'],
    [pluck, shot],
    (e) => events.push(e),
    depsOf([fx]),
  );
  const refusals = events
    .filter((e) => e.event === 'refuse')
    .map((e) => {
      assert.ok(e.refusal);
      return e.refusal;
    });
  assert.deepEqual(
    refusals.map((r) => r.module),
    ['someone/pluck'],
  );
  assert.deepEqual(out.uploaded, ['someone/shot']);
  assert.deepEqual([...dev.files.keys()].toSorted(), [shot.path, 'services/fx.dks'].toSorted());
  // every ticked module refused: only the refusals are emitted
  const only: TransferEvent[] = [];
  const none = await install(
    session(new FakeDevice()),
    headers,
    ['someone/pluck'],
    [pluck],
    (e) => only.push(e),
    depsOf([fx]),
  );
  assert.deepEqual(
    only.map((e) => e.event),
    ['refuse'],
  );
  assert.deepEqual(none.uploaded, []);
});

test('install with services: a service that fails VERIFY stops the install before any module is uploaded', async () => {
  const fx = service('fx');
  const dev = new FakeDevice();
  dev.corrupt = true;
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['fx']), needsOf))!;
  await assert.rejects(
    install(session(dev), headers, ['someone/pluck'], [pluck], () => {}, depsOf([fx])),
    /services\/fx\.dks: .*did not keep the file/,
  );
  assert.ok(!dev.files.has(pluck.path));
});

test('install with every module refused uploads nothing and finds nothing on the card', async () => {
  const lfo = service('lfo', PORT_NEED);
  const dev = deviceOn();
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['lfo']), needsOf))!;
  const out = await install(session(dev), headers, ['someone/pluck'], [pluck], () => {}, depsOf([lfo], { ports: [] }));
  assert.deepEqual([out.uploaded, out.onCard], [[], []]);
  assert.equal(dev.files.size, 0);
});

test('installOutcome: all refused names the modules (the install fails; the Log has the reasons), some refused names them, a module on the card counts as installed', () => {
  const r = (module: string) => ({ module, service: 'fx', kind: 'no-port' as const });
  const all = installOutcome({ uploaded: [], onCard: [], refused: [r('a/one'), r('a/two')] }, DONE_ON_CARD);
  assert.deepEqual(all, { nothing: ['a/one', 'a/two'] });
  const some = installOutcome({ uploaded: ['a/plain'], onCard: [], refused: [r('a/one')] }, DONE_ON_CARD);
  assert.deepEqual(some, { message: `${DONE_ON_CARD} Not installed: a/one.` });
  const same = installOutcome({ uploaded: [], onCard: ['a/plain'], refused: [r('a/one')] }, DONE_ON_CARD);
  assert.deepEqual(same, { message: `${DONE_ON_CARD} Not installed: a/one.` });
  assert.deepEqual(installOutcome({ uploaded: [], onCard: [], refused: [] }, DONE_ON_CARD), { message: DONE_ON_CARD });
});

test('buildView with services: no port file for the firmware refuses the modules that need one and shows the service not on the device', async () => {
  const lfo = service('lfo', PORT_NEED);
  const dev = deviceOn();
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['lfo']), needsOf))!;
  const v = await buildView(session(dev), headers, [pluck], depsOf([lfo], { ports: [] }));
  assert.deepEqual(
    v.refusals?.map((r) => [r.module, r.kind]),
    [['someone/pluck', 'no-port']],
  );
  assert.equal(v.modules[0].services?.[0]?.state, 'not on device');
});

test('refreshServices (Flash): a .dks or .dkport on the card with other bytes is replaced, an equal one and one the workbench lacks stay', async () => {
  const fx = service('fx');
  const lfo = service('lfo', PORT_NEED);
  const port = portFile('dt-1');
  const dev = new FakeDevice();
  dev.files.set('modules/m.dkm', needing('x/m', ['fx', 'lfo']));
  dev.files.set('services/fx.dks', Buffer.from('old build'));
  dev.files.set('services/lfo.dks', lfo.bytes);
  dev.files.set('services/other.dks', Buffer.from('not ours'));
  dev.files.set('ports/dt-1.dkport', Buffer.from('old port'));
  const events: TransferEvent[] = [];
  const replaced = await refreshServices(session(dev), headers, depsOf([fx, lfo], { ports: [port] }), [], (e) =>
    events.push(e),
  );
  assert.deepEqual(replaced.toSorted(), ['ports/dt-1.dkport', 'services/fx.dks']);
  assert.deepEqual(dev.files.get('services/fx.dks'), fx.bytes);
  assert.deepEqual(dev.files.get('ports/dt-1.dkport'), port.bytes);
  assert.deepEqual(dev.files.get('services/other.dks'), Buffer.from('not ours'));
  assert.ok(events.some((e) => e.event === 'verify' && e.kind === 'service' && e.ok));
});

test('install with services: a .dks that no module on the card needs any more is deleted', async () => {
  const fx = service('fx');
  const old = service('old');
  const dev = new FakeDevice();
  dev.files.set('services/old.dks', old.bytes);
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['fx']), needsOf))!;
  const events: TransferEvent[] = [];
  await install(session(dev), headers, ['someone/pluck'], [pluck], (e) => events.push(e), depsOf([fx, old]));
  assert.deepEqual([...dev.files.keys()].toSorted(), [pluck.path, 'services/fx.dks'].toSorted());
  assert.deepEqual(
    events.filter((e) => e.event === 'delete'),
    [{ event: 'delete', path: 'services/old.dks', why: 'unused-service' }],
  );
});

test('the module path is modules/<kind>/<author>-<name>.dkm, the kind from the module`s records', async () => {
  assert.equal(modulePath('someone/analog', 'Machines'), 'modules/machine/someone-analog.dkm');
  assert.equal(modulePath('someone/lfo_shapes_1', 'LFO shapes'), 'modules/lfo-shape/someone-lfo_shapes_1.dkm');
  assert.equal(modulePath('tools/bootscreen', 'Tools'), 'modules/tool/tools-bootscreen.dkm');
  assert.equal(modulePath('a/gain', 'Effects'), 'modules/fx/a-gain.dkm');
  // the kind is the group of the file: a file with a machine key is in modules/machine/
  const m = (await libraryModule(headers, dkm('someone/pluck', { machine: 1, size: 900 }), needsOf))!;
  assert.equal(m.path, 'modules/machine/someone-pluck.dkm');
});

test('the one-time migration renames the flat module files to their kind folders and writes the selection again', async () => {
  const dev = deviceOn();
  const machine = dkm('someone/pluck', { machine: 1, size: 900 });
  const tool = dkm('digikit/probe', { size: 600 });
  dev.files.set('modules/pluck.dkm', machine);
  dev.files.set('modules/probe.dkm', tool);
  dev.files.set('modules/notes.dkm', Buffer.from('not a module'));
  dev.files.set('modules/machine/x-y.dkm', dkm('x/y', { machine: 1, size: 500 }));
  // the last boot selected the pluck, by its old file name (LOADS lists what the boot selected)
  dev.loadFailures = [{ name: 'pluck.dkm', result: -7 }];
  const events: TransferEvent[] = [];
  const { moved } = await migrateModuleFolders(session(dev), headers, await session(dev).info(), (e) => events.push(e));
  assert.deepEqual(moved, [
    ['modules/pluck.dkm', 'modules/machine/someone-pluck.dkm'],
    ['modules/probe.dkm', 'modules/tool/digikit-probe.dkm'],
  ]);
  assert.deepEqual([...dev.files.keys()].toSorted(), [
    'modules/machine/someone-pluck.dkm',
    'modules/machine/x-y.dkm',
    'modules/notes.dkm',
    'modules/tool/digikit-probe.dkm',
  ]);
  assert.deepEqual(dev.files.get('modules/machine/someone-pluck.dkm'), machine, 'the bytes stay');
  assert.deepEqual(
    events.find((e) => e.event === 'select')?.paths,
    ['modules/machine/someone-pluck.dkm'],
    'the selection is written again, at the new path',
  );
  assert.deepEqual(dev.selection, ['modules/machine/someone-pluck.dkm']);
  // nothing moves a second time
  assert.deepEqual((await migrateModuleFolders(session(dev), headers, await session(dev).info())).moved, []);
});

test('migration: a module is found by the id in its header, whatever the file name is', async () => {
  const dev = deviceOn();
  // the old flat name is not the last part of the id
  dev.files.set('modules/odd-name.dkm', dkm('someone/pluck', { machine: 1, size: 900 }));
  const { moved } = await migrateModuleFolders(session(dev), headers, await session(dev).info());
  assert.deepEqual(moved, [['modules/odd-name.dkm', 'modules/machine/someone-pluck.dkm']]);
});

test('migration: an interrupted run (files moved, selection not written) writes the selection at the next run', async () => {
  const dev = deviceOn();
  dev.files.set('modules/machine/someone-pluck.dkm', dkm('someone/pluck', { machine: 1, size: 900 }));
  dev.loadFailures = [{ name: 'pluck.dkm', result: -7 }]; // the last boot selected the old flat name
  const events: TransferEvent[] = [];
  const { moved } = await migrateModuleFolders(session(dev), headers, await session(dev).info(), (e) => events.push(e));
  assert.deepEqual(moved, []);
  assert.deepEqual(dev.selection, ['modules/machine/someone-pluck.dkm']);
});

test('migration: a menu selection of files already in place is left alone', async () => {
  const dev = deviceOn();
  dev.files.set('modules/machine/someone-pluck.dkm', dkm('someone/pluck', { machine: 1, size: 900 }));
  dev.loadFailures = [{ name: 'someone-pluck.dkm', result: -7 }];
  dev.selection = ['modules/machine/someone-pluck.dkm', 'modules/machine/other.dkm'];
  await migrateModuleFolders(session(dev), headers, await session(dev).info());
  assert.deepEqual(dev.selection, ['modules/machine/someone-pluck.dkm', 'modules/machine/other.dkm']);
});

test('migration: the new path holds the same file: the flat copy is deleted; another file: a conflict, nothing changes', async () => {
  const dev = deviceOn();
  const pluck = dkm('someone/pluck', { machine: 1, size: 900 });
  dev.files.set('modules/pluck.dkm', pluck);
  dev.files.set('modules/machine/someone-pluck.dkm', pluck);
  const probeA = dkm('digikit/probe', { size: 600, salt: 1 });
  const probeB = dkm('digikit/probe', { size: 700, salt: 2 });
  dev.files.set('modules/probe.dkm', probeA);
  dev.files.set('modules/tool/digikit-probe.dkm', probeB);
  const events: TransferEvent[] = [];
  const out = await migrateModuleFolders(session(dev), headers, await session(dev).info(), (e) => events.push(e));
  assert.ok(!dev.files.has('modules/pluck.dkm'));
  assert.deepEqual(out.conflicts, [
    { id: 'digikit/probe', path: 'modules/probe.dkm', to: 'modules/tool/digikit-probe.dkm' },
  ]);
  assert.ok(dev.files.has('modules/probe.dkm') && dev.files.has('modules/tool/digikit-probe.dkm'));
  assert.ok(events.some((e) => e.event === 'conflict'));
});

test('install moves the copy of a module whose kind changed instead of leaving two', async () => {
  const dev = deviceOn();
  const asTool = dkm('someone/pluck', { size: 900 });
  dev.files.set('modules/tool/someone-pluck.dkm', asTool);
  const machine = (await libraryModule(headers, dkm('someone/pluck', { machine: 1, size: 900 }), needsOf))!;
  dev.loadFailures = [{ name: 'someone-pluck.dkm', result: -7 }];
  await install(session(dev), headers, ['someone/pluck'], [machine]);
  assert.deepEqual([...dev.files.keys()], ['modules/machine/someone-pluck.dkm']);
  assert.deepEqual(dev.selection, ['modules/machine/someone-pluck.dkm']);
});

/** Two modules in files of one name, both in place, and a selected pluck that an install as a machine moves. */
function sameNameDevice(): FakeDevice {
  const dev = deviceOn();
  dev.files.set('modules/machine/x.dkm', dkm('x/one', { machine: 1, size: 500 }));
  dev.files.set('modules/tool/x.dkm', dkm('x/two', { size: 600 }));
  dev.files.set('modules/tool/someone-pluck.dkm', dkm('someone/pluck', { size: 900 }));
  dev.loadFailures = [
    { name: 'x.dkm', result: -7 },
    { name: 'someone-pluck.dkm', result: -7 },
  ];
  return dev;
}

test('install: a selected file name that fits two files is a conflict before anything is written', async () => {
  const dev = sameNameDevice();
  const before = [...dev.files];
  const machine = (await libraryModule(headers, dkm('someone/pluck', { machine: 1, size: 900 }), needsOf))!;
  const out = await install(session(dev), headers, ['someone/pluck'], [machine], () => {}, depsOf([]));
  assert.deepEqual(out.conflicts, [
    {
      id: 'someone/pluck',
      path: 'modules/tool/someone-pluck.dkm',
      to: 'modules/machine/someone-pluck.dkm',
      files: ['modules/machine/x.dkm', 'modules/tool/x.dkm'],
    },
  ]);
  assert.deepEqual(
    dev.seen.filter((c) => ['RENAME', 'DELETE', 'SELECT'].includes(c)),
    [],
  );
  assert.deepEqual([...dev.files], before);
});

test('install: the id MODULES lists decides which file of one name was selected', async () => {
  const dev = sameNameDevice();
  dev.loaded = ['x/one'];
  const machine = (await libraryModule(headers, dkm('someone/pluck', { machine: 1, size: 900 }), needsOf))!;
  await install(session(dev), headers, ['someone/pluck'], [machine], () => {}, depsOf([]));
  assert.deepEqual(dev.selection, ['modules/machine/x.dkm', machine.path]);
});

test('migration: an unfinished selection write with an ambiguous name writes nothing and says why', async () => {
  const dev = sameNameDevice();
  dev.files.delete('modules/tool/someone-pluck.dkm');
  dev.files.set('modules/machine/someone-pluck.dkm', dkm('someone/pluck', { machine: 1, size: 900 }));
  dev.loadFailures = [
    { name: 'x.dkm', result: -7 },
    { name: 'pluck.dkm', result: -7 },
  ];
  const events: TransferEvent[] = [];
  await migrateModuleFolders(session(dev), headers, await session(dev).info(), (e) => events.push(e));
  assert.deepEqual(
    events.filter((e) => e.event === 'stale-selection'),
    [
      {
        event: 'stale-selection',
        reason: 'ambiguous',
        names: ['x.dkm'],
        files: ['modules/machine/x.dkm', 'modules/tool/x.dkm'],
      },
    ],
  );
});

// the modules of the misfiled card that the tests act on
const [MACHINE_A, MACHINE_B, , MACHINE_C] = MISFILED_MACHINES;
const [TOOL_A, TOOL_B] = MISFILED_TOOLS;
const labelOf = (id: string): string => id.split('/')[1];
/** Where an install puts a machine of the misfiled card. */
const machinePath = (id: string): string => misfiledPath(id).replace('modules/tool/', 'modules/machine/');

/** A device with `misfiledCard()`; `headers` decodes its files as the real decoder does, with no readable table. */
function misfiledDevice(): FakeDevice {
  const dev = deviceOn();
  const card = misfiledCard();
  for (const [path, bytes] of card.files) {
    if (path.endsWith('.dkm')) headers.add(bytes, { table: null });
    dev.files.set(path, bytes);
  }
  for (const dir of card.dirs) dev.dirs.add(dir);
  return dev;
}

test('install on a card of old builds moves only the installed module to its folder', async () => {
  const dev = misfiledDevice();
  const before = [...dev.files.keys()];
  const shot = (await libraryModule(headers, dkm(MACHINE_B, { machine: 1, size: 900, salt: 9 }), needsOf))!;
  await install(session(dev), headers, [MACHINE_B], [shot]);
  assert.deepEqual(
    [...dev.files.keys()].toSorted(),
    [...before.filter((p) => p !== misfiledPath(MACHINE_B)), machinePath(MACHINE_B)].toSorted(),
  );
  assert.deepEqual(dev.files.get(machinePath(MACHINE_B)), shot.bytes);
});

/** A current build of every module of the misfiled card (the salt tells its header apart from the old file's). */
const misfiledLibrary = async () =>
  Promise.all(
    MISFILED_IDS.map(
      async (id) => (await libraryModule(headers, dkm(id, { machine: 1, size: 900, salt: 9 }), needsOf))!,
    ),
  );

/** The module files of the misfiled card as LIST names them, and their header bytes. */
const misfiledModuleFiles = () => {
  const files = [...misfiledDevice().files].filter(([path]) => path.endsWith('.dkm'));
  return {
    card: files.map(([path, b]) => ({ path, size: b.length, hash: fileHashHex(b) })),
    read: Object.fromEntries(files.map(([path, head]) => [path, { head }])),
  };
};

test('Transfer on the misfiled card: every module matches its file in modules/tool/; unread headers claim nothing', async () => {
  const lib = await misfiledLibrary();
  const view = await buildView(session(misfiledDevice()), headers, lib);
  assert.deepEqual(view.modules.map((r) => r.card_path).toSorted(), MISFILED_IDS.map(misfiledPath).toSorted());
  assert.deepEqual(
    view.card_only.map((r) => r.card_path),
    ['ports/dt2-1.17.dkport'],
  );
  assert.ok(!deviceGroups(view, undefined).some((g) => g.group === NOT_IN_LIBRARY));
  assert.match(storageLine(view), /^Modules: 14 files, /);
  // a file in the "wrong" folder is deleted and loaded by where it is, not by where an install puts it
  const shot = view.modules.find((r) => r.id === MACHINE_B)!;
  assert.equal(shot.target_path, machinePath(MACHINE_B));
  assert.deepEqual(deletePaths(view, new Set([misfiledPath(MACHINE_B)])), [misfiledPath(MACHINE_B)]);
  assert.deepEqual(liveActions(shot), ['load']);

  const unread = mergeView(headers, lib, misfiledModuleFiles().card, [], null, {});
  assert.ok(unread.modules.every((r) => r.on_card === 'no'));
  assert.ok(unread.card_only.every((r) => !r.not_in_library && !r.second_copy));
});

test('Transfer: card headers that give no id claim nothing about any library module or card file', async () => {
  const lib = await misfiledLibrary();
  const { card } = misfiledModuleFiles();
  const failed = Object.fromEntries(card.map((c) => [c.path, { head: new Uint8Array(0), failed: true as const }]));
  const view = mergeView(headers, lib, card, [], null, failed);
  assert.ok(view.modules.every((r) => localTags(r).length === 0));
  assert.ok(view.card_only.every((r) => !r.not_in_library));
});

test('install: a selected module in another folder still gives the key warning', async () => {
  const dev = misfiledDevice();
  const other = dev.files.get(misfiledPath(TOOL_A))!;
  dev.loadFailures = [{ name: misfiledPath(TOOL_A).split('/').pop()!, result: 0, state: 1 }];
  const lib = [
    ...(await misfiledLibrary()).filter((m) => m.id === MACHINE_B),
    (await anyModule(headers, other, needsOf))!,
  ];
  setFitReader({
    ...everythingFits,
    keys: (_bytes, o) => ({ repeat: null, shared: o ? { kind: 2, key: 0x00a10100 } : null, missing: null }),
  });
  try {
    const events: TransferEvent[] = [];
    await install(session(dev), headers, [MACHINE_B], lib, (e) => events.push(e), depsOf([]));
    assert.deepEqual(
      events.filter((e) => e.event === 'keys').map((e) => e.text),
      [
        `${labelOf(MACHINE_B)} and ${labelOf(TOOL_A)} both have the machine key 0x00a10100: the second is refused at the next boot`,
      ],
    );
  } finally {
    setFitReader(everythingFits);
  }
});

test('Transfer: of two files with one id, the one not at the target path is a second copy', async () => {
  const dev = misfiledDevice();
  const lib = await misfiledLibrary();
  const shot = lib.find((m) => m.id === MACHINE_B)!;
  dev.files.set(shot.path, shot.bytes);
  const view = await buildView(session(dev), headers, lib);
  assert.equal(view.modules.find((r) => r.id === shot.id)!.card_path, shot.path);
  const copy = view.card_only.find((r) => r.card_path === misfiledPath(shot.id))!;
  assert.deepEqual([copy.id, copy.second_copy, copy.not_in_library], [null, shot.id, undefined]);
  assert.deepEqual(deletePaths(view, new Set([copy.card_path!])), [copy.card_path]);
});

test('Files on the misfiled card: the modules are in the library; an unread header gets no mark', async () => {
  const lib = await misfiledLibrary();
  const { card, read } = misfiledModuleFiles();
  assert.deepEqual(
    [...libraryMarks(headers, card, read, { modules: lib }).values()],
    MISFILED_IDS.map(() => 'other version'),
  );
  assert.equal(libraryMarks(headers, card, {}, { modules: lib }).size, 0);
});

test('stale update: a refused machine lying in modules/tool/ is updated and ends in modules/machine/', async () => {
  const dev = misfiledDevice();
  const lib = await misfiledLibrary();
  const booted: string[][] = [];
  const backend = {
    list: () => buildView(session(dev), headers, lib),
    install: async (ids: string[]) => {
      const out = await install(session(dev), headers, ids, lib, () => {}, depsOf([]));
      return { ...out, refused: out.refused ?? [], failed: [], conflicts: out.conflicts ?? [] };
    },
    addToBootSelection: async (paths: string[]) => {
      booted.push(paths);
      return { selection: paths, loaded: [], modules: [], loads: [], failed: [] };
    },
  } as unknown as StaleBackend;
  const stale = staleModules(
    [
      {
        index: 0,
        name: misfiledPath(MACHINE_B).split('/').pop()!,
        state: 'REFUSED',
        result: E_CONTRACT,
        detail: [0, 0],
      },
    ],
    await cardRows(backend),
  );
  assert.deepEqual(stale, { update: [MACHINE_B], noSource: [] });
  await updateStaleModules(backend, stale.update);
  assert.deepEqual(booted, [[machinePath(MACHINE_B)]]);
  assert.ok(dev.files.has(machinePath(MACHINE_B)));
  assert.ok(!dev.files.has(misfiledPath(MACHINE_B)));
});

test('stale update: a differing second copy gives that module the conflict text, the others update', async () => {
  const dev = misfiledDevice();
  const lib = await misfiledLibrary();
  const target = machinePath(MACHINE_B);
  const other = dkm(MACHINE_B, { machine: 1, size: 900, salt: 7 });
  dev.files.set(target, other);
  const backend = {
    list: () => buildView(session(dev), headers, lib),
    install: async (ids: string[], emit: (e: TransferEvent) => void) => {
      const out = await install(session(dev), headers, ids, lib, emit, depsOf([]));
      assert.deepEqual(installOutcome({ ...out, refused: [] }, DONE_ON_CARD), {
        message: `${DONE_ON_CARD} Not installed: ${MACHINE_B}.`,
      });
      return { ...out, refused: out.refused ?? [], failed: [], conflicts: out.conflicts ?? [] };
    },
    addToBootSelection: async (paths: string[]) => {
      booted.push(paths);
      return { selection: paths, loaded: [], modules: [], loads: [], failed: [] };
    },
  } as unknown as StaleBackend;
  const booted: string[][] = [];
  const out = await updateStaleModules(backend, [MACHINE_B, MACHINE_A]);
  assert.deepEqual(booted, [[machinePath(MACHINE_A)]], 'the other file at the target is not loaded');
  assert.deepEqual(out.outcomes, [
    {
      id: MACHINE_B,
      ok: false,
      reason: conflictText([{ id: MACHINE_B, path: misfiledPath(MACHINE_B), to: target }]),
    },
    { id: MACHINE_A, ok: true },
  ]);
  assert.deepEqual(dev.files.get(target), other);
  assert.ok(dev.files.has(misfiledPath(MACHINE_B)));
});

/** The boot report of the misfiled card: every file selected by its old leaf name, those of `refused` refused as built for an older runtime. */
const misfiledBoot = (refused: string[] = []) =>
  MISFILED_IDS.map((id) => {
    const name = misfiledPath(id).split('/').pop()!;
    return refused.includes(id) ? { name, result: E_CONTRACT, state: 2 } : { name, result: 0, state: 1 };
  });

/** The misfiled card's selection with the modules of `moved` in modules/machine/. */
const misfiledSelection = (moved: string[]) =>
  MISFILED_IDS.map((id) => (moved.includes(id) ? machinePath(id) : misfiledPath(id)));

test("install of one machine on the misfiled card, with the app's deps: nothing else is moved or deleted", async () => {
  const dev = misfiledDevice();
  // a port file that reads, which no file is known to need
  dev.files.set('ports/dt2-1.17.dkport', portFile('dt2-1.17').bytes);
  dev.loadFailures = misfiledBoot();
  const before = [...dev.files.keys()];
  const bd = (await libraryModule(headers, dkm(MACHINE_C, { machine: 1, size: 900, salt: 9 }), needsOf))!;
  await install(session(dev), headers, [bd.id], [bd], () => {}, depsOf([service('fx')]));
  assert.deepEqual(
    [...dev.files.keys()].toSorted(),
    [...before.filter((p) => p !== misfiledPath(bd.id)), bd.path].toSorted(),
  );
  assert.deepEqual(
    dev.seen.filter((c) => ['RENAME', 'DELETE'].includes(c)),
    ['RENAME'],
  );
  assert.deepEqual(dev.selection, misfiledSelection([bd.id]));
});

test('update on the misfiled card: the two refused modules are rebuilt, the others are untouched, one restart', async () => {
  const dev = misfiledDevice();
  const refused: string[] = [TOOL_A, TOOL_B];
  dev.loadFailures = misfiledBoot(refused);
  const before = new Map(dev.files);
  const lib = await misfiledLibrary();
  const booted: string[][] = [];
  const backend = {
    list: () => buildView(session(dev), headers, lib),
    install: async (ids: string[]) => {
      const out = await install(session(dev), headers, ids, lib, () => {}, depsOf([]));
      return { ...out, refused: out.refused ?? [], failed: [], conflicts: out.conflicts ?? [] };
    },
    addToBootSelection: async (paths: string[]) => {
      booted.push(paths);
      return { selection: paths, loaded: [], modules: [], loads: [], failed: [] };
    },
  } as unknown as StaleBackend;
  await updateStaleModules(backend, refused);
  const rebuilt = refused.map((id) => lib.find((m) => m.id === id)!);
  assert.deepEqual(booted, [rebuilt.map((m) => m.path)]);
  for (const m of rebuilt) assert.deepEqual(dev.files.get(m.path), m.bytes);
  const old = refused.map(misfiledPath);
  for (const [path, bytes] of before) if (!old.includes(path)) assert.deepEqual(dev.files.get(path), bytes, path);
  assert.equal(dev.files.size, before.size);
  assert.deepEqual(dev.selection, misfiledSelection(refused));
});

test('unknown needs keep every service; once every file reads, the unused one is deleted', async () => {
  const dev = new FakeDevice();
  const old = dkm('someone/old', { size: 900 });
  headers.add(old, { table: null });
  const current = (await libraryModule(headers, dkm('someone/old', { size: 900, salt: 9 }), needsOf))!;
  const other = (await libraryModule(headers, dkm('someone/other', { size: 900 }), needsOf))!;
  dev.files.set(current.path, old);
  dev.files.set('services/spare.dks', service('spare').bytes);
  const lib = [current, other];
  await install(session(dev), headers, [other.id], lib, () => {}, depsOf([]));
  assert.ok(dev.files.has('services/spare.dks'));
  await install(session(dev), headers, [current.id], lib, () => {}, depsOf([]));
  assert.ok(!dev.files.has('services/spare.dks'));
});

test('delete: with a file whose needs are unknown no service goes, and the file is named', async () => {
  const dev = new FakeDevice();
  const old = dkm('someone/old', { size: 900, salt: 3 });
  headers.add(old, { table: null });
  dev.files.set('modules/old.dkm', old);
  dev.files.set('modules/pluck.dkm', needing('someone/pluck', ['fx']));
  dev.files.set('services/fx.dks', service('fx').bytes);
  const events: TransferEvent[] = [];
  const out = await deleteFiles(session(dev), headers, ['modules/pluck.dkm'], (e) => events.push(e));
  assert.deepEqual(out.deleted, ['modules/pluck.dkm']);
  assert.deepEqual(events.find((e) => e.event === 'unchecked')?.paths, ['modules/old.dkm']);
});

test('a refused install leaves the card as it is', async () => {
  const dev = misfiledDevice();
  const before = [...dev.files];
  const shot = (await libraryModule(headers, needing(MACHINE_B, ['ghost']), needsOf))!;
  const out = await install(session(dev), headers, [MACHINE_B], [shot], () => {}, depsOf([]));
  assert.equal(out.refused?.length, 1);
  assert.deepEqual([...dev.files], before);
  assert.deepEqual(
    dev.seen.filter((c) => ['RENAME', 'DELETE', 'SELECT'].includes(c)),
    [],
  );
});

test('install refuses a module id or path the selection cannot hold', async () => {
  const long = (await libraryModule(headers, dkm('someone/' + 'x'.repeat(30), { machine: 1, size: 900 }), needsOf))!;
  assert.match(long.path_error ?? '', /at most 31/);
  await assert.rejects(install(session(deviceOn()), headers, [long.id], [long]), /at most 31/);
  assert.throws(() => modulePath('a'.repeat(32), 'Tools'), /at most 31/);
  assert.equal(modulePath('someone/blur', 'Filters'), 'modules/filter/someone-blur.dkm');
});

/** A card with pluck (needs fx and machines), shot (needs machines) and the two services. */
function cardWithServices(): FakeDevice {
  const dev = new FakeDevice();
  dev.files.set('modules/pluck.dkm', needing('someone/pluck', ['fx', 'machines']));
  dev.files.set('modules/shot.dkm', needing('someone/shot', ['machines']));
  dev.files.set('services/fx.dks', service('fx').bytes);
  dev.files.set('services/machines.dks', service('machines').bytes);
  return dev;
}

test('delete: a module takes its now-unused .dks with it and keeps the one another module needs', async () => {
  const dev = cardWithServices();
  const events: TransferEvent[] = [];
  const out = await deleteFiles(session(dev), headers, ['modules/pluck.dkm'], (e) => events.push(e));
  assert.deepEqual(out, { deleted: ['modules/pluck.dkm', 'services/fx.dks'] });
  assert.deepEqual([...dev.files.keys()].toSorted(), ['modules/shot.dkm', 'services/machines.dks']);
  assert.deepEqual(
    events.find((e) => e.event === 'keep'),
    { event: 'keep', path: 'services/machines.dks', by: ['modules/shot.dkm'] },
  );
  assert.deepEqual(
    events.find((e) => e.event === 'delete' && e.why),
    { event: 'delete', path: 'services/fx.dks', why: 'unused-service' },
  );
});

test('delete: a module takes its service and the port file only that service needed with it', async () => {
  const dev = deviceOn();
  const lfo = service('lfo', PORT_NEED);
  dev.files.set('modules/mod.dkm', needing('someone/mod', ['lfo']));
  dev.files.set('services/lfo.dks', lfo.bytes);
  dev.files.set('ports/dt-1.dkport', portFile('dt-1').bytes);
  const events: TransferEvent[] = [];
  const out = await deleteFiles(session(dev), headers, ['modules/mod.dkm'], (e) => events.push(e));
  assert.deepEqual(out, { deleted: ['modules/mod.dkm', 'services/lfo.dks', 'ports/dt-1.dkport'] });
  assert.equal(dev.files.size, 0);
  assert.deepEqual(
    events.filter((e) => e.event === 'delete' && e.why).map((e) => e.path),
    ['services/lfo.dks', 'ports/dt-1.dkport'],
  );
});

test('delete: a needed .dks named alone is refused before any DELETE', async () => {
  const dev = cardWithServices();
  await assert.rejects(
    deleteFiles(session(dev), headers, ['services/machines.dks']),
    /machines service is needed by .*shot.*Delete that module first/,
  );
  assert.ok(!dev.seen.includes('DELETE'));
  assert.equal(dev.files.size, 4);
});

test('buildView with services: a library module lists its services with their state, a card .dks says what needs it', async () => {
  const fx = service('fx');
  const machines = service('machines');
  const dev = new FakeDevice();
  dev.files.set('services/fx.dks', fx.bytes);
  const newer = machines.bytes.slice();
  newer[0x70] ^= 1;
  dev.files.set('services/machines.dks', newer); // another whole file than the workbench's
  const pluck = (await libraryModule(headers, needing('someone/pluck', ['fx', 'machines', 'ghost']), needsOf))!;
  const shot = (await libraryModule(headers, needing('someone/shot', ['fx']), needsOf))!;
  dev.files.set(shot.path, shot.bytes);
  const view = await buildView(session(dev), headers, [pluck, shot], depsOf([fx, machines]));
  const rows = Object.fromEntries(view.modules.map((r): [string, typeof r] => [String(r.id), r]));
  assert.deepEqual(
    rows['someone/pluck'].services?.map((r) => [r.stem, r.state]),
    [
      ['fx', 'on device'],
      ['machines', 'differs'],
    ],
  );
  assert.equal(rows['someone/pluck'].service_refusal?.module, 'someone/pluck');
  assert.equal(rows['someone/shot'].service_refusal, undefined);
  assert.deepEqual(
    rows['someone/shot'].services?.map((r) => [r.stem, r.state]),
    [['fx', 'on device']],
  );
  assert.equal(view.refusals?.length, 1);
  const fxRow = view.card_only.find((r) => r.card_path === 'services/fx.dks')!;
  assert.deepEqual(fxRow.needed_by, [shot.path]);
});

test('the installed copy supplies the destination dependencies, including transitive card-only services', async () => {
  const libraryFx = service('fx', [[nameHash('library-only'), V1_0, true]]);
  const localOnly = service('library-only');
  const installedFx = service('fx', [
    [nameHash('card-helper'), V1_0, true],
    [nameHash('unused'), V1_0, false],
    ...PORT_NEED,
  ]);
  const helper = service('card-helper');
  const unused = service('unused');
  const port = portFile('dt-1');
  const libraryModuleCopy = (await libraryModule(headers, needing('someone/pluck', ['library-only']), needsOf))!;
  const dev = deviceOn();
  dev.files.set(libraryModuleCopy.path, needing('someone/pluck', ['fx', 'card-helper', 'runtime', 'library-only']));
  dev.files.set('modules/card-only.dkm', needing('someone/shot', ['fx']));
  for (const provider of [installedFx, helper, unused, port]) dev.files.set(provider.path, provider.bytes);

  const view = await buildView(
    session(dev),
    headers,
    [libraryModuleCopy],
    depsOf([libraryFx, localOnly], { runtimeServices: new Set([nameHash('runtime')]) }),
  );
  const [pluck] = view.modules;
  assert.equal(pluck.on_card, 'other version');
  assert.deepEqual(dependencyBadge(pluck.services), {
    text: '1 dep',
    lines: ['library-only service · not on device · 1.2 · 800 B'],
  });
  assert.deepEqual(dependencyBadge(pluck.card_services), {
    text: '3 deps',
    lines: [
      'card-helper service · on device · 1.2 · 800 B',
      'fx service · on device · 1.2 · 800 B',
      'library-only service · not on device',
    ],
  });
  const cardOnly = view.card_only.find((r) => r.card_path === 'modules/card-only.dkm')!;
  assert.deepEqual(
    cardOnly.card_services?.map((r) => r.path),
    [helper.path, installedFx.path],
  );
  assert.equal(dependencyBadge(view.card_only.find((r) => r.card_path === unused.path)?.card_services), undefined);

  // a service file is no row; the one no module needs is selected for Delete by the header link
  const visible = [cardOnly.card_path!, libraryModuleCopy.path];
  assert.deepEqual(
    onDeviceWithPending(view, undefined).map((r) => r.card_path),
    visible,
  );
  assert.deepEqual(deletePaths(view, new Set(dev.files.keys())), [...visible, unused.path]);
  assert.equal(onDevice(view).length, 6);
  assert.equal(portLine(view)?.state, 'ok', 'the port file shows in the header, not as a row');
  assert.match(storageLine(view), /^Modules: 2 files, /); // module files only: no service, no port file

  const progress = startProgress([], false, {}, [{ id: 'fx', path: installedFx.path, bytes: 800 }]);
  assert.equal(
    onDeviceWithPending(view, progress, true).find((r) => (r.card_path ?? r.target_path) === installedFx.path),
    undefined,
  );
  assert.deepEqual(
    onDeviceWithPending(view, progress).map((r) => r.card_path),
    visible,
  );
});

test('an unread card header lists a service nothing known needs as possibly unused, still deletable', async () => {
  const dev = new FakeDevice();
  const fx = service('fx');
  const spare = service('spare');
  dev.files.set('modules/shot.dkm', needing('someone/shot', ['fx']));
  dev.files.set('modules/unread.dkm', needing('someone/unread', []));
  dev.files.set(fx.path, fx.bytes);
  dev.files.set(spare.path, spare.bytes);
  const s = session(dev);
  const header = s.header.bind(s);
  s.header = async (path) => {
    if (path === 'modules/unread.dkm')
      throw new DkError({ error: 'Unreadable header', kind: 'device', status: 'E_READ' });
    return header(path);
  };
  const view = await buildView(s, headers, []);
  const paths = onDeviceWithPending(view, undefined).map((row) => row.card_path!);
  // the service is no row; with an unread file it is listed as possibly unused, and stays deletable
  assert.ok(!paths.includes(fx.path) && !paths.includes(spare.path));
  assert.deepEqual(unusedServices(view), { paths: [spare.path], verified: false });
  assert.deepEqual(deletePaths(view, new Set([...paths, fx.path, spare.path])), [...paths, spare.path]);
});

test('installed dependencies still appear without any library services', async () => {
  const dev = new FakeDevice();
  const fx = service('fx');
  dev.files.set('modules/card-only.dkm', needing('someone/shot', ['fx', 'runtime']));
  dev.files.set(fx.path, fx.bytes);
  dev.files.set('services/backup/fx.dks', fx.bytes);
  dev.files.set('services/fx-copy.dks', fx.bytes);
  const view = await buildView(session(dev), headers, []);
  assert.deepEqual(
    onDeviceWithPending(view, undefined).map((r) => r.card_path),
    ['modules/card-only.dkm'],
  );
  // the copies of the service at other paths are no row either, and a module on the card needs what they provide: none is unused
  assert.deepEqual(unusedServices(view).paths, []);
  assert.deepEqual(
    dependencyBadge(view.card_only.find((r) => r.card_path === 'modules/card-only.dkm')?.card_services),
    {
      text: '1 dep',
      lines: ['fx service · on device · 1.2 · 800 B'],
    },
  );
});

test('install with services: a module that needs the port file itself gets it uploaded', async () => {
  const dev = deviceOn();
  const direct = (await libraryModule(headers, withTable(dkm('someone/raw', { size: 500 }), 0, PORT_NEED), needsOf))!;
  const matching = portFile('mine');
  const events: TransferEvent[] = [];
  const out = await install(
    session(dev),
    headers,
    ['someone/raw'],
    [direct],
    (e) => events.push(e),
    depsOf([], { ports: [matching] }),
  );
  assert.deepEqual(out.uploaded, ['someone/raw']);
  assert.deepEqual(dev.files.get('ports/mine.dkport'), matching.bytes);
});

test('buildView: a port file of another firmware on the card is listed as for that firmware, not as needed', async () => {
  const dev = deviceOn();
  const mine = portFile('mine');
  const theirs = portFile('theirs', FW_OTHER);
  dev.files.set('ports/mine.dkport', mine.bytes);
  dev.files.set('ports/theirs.dkport', theirs.bytes);
  const direct = (await libraryModule(headers, withTable(dkm('someone/raw', { size: 500 }), 0, PORT_NEED), needsOf))!;
  dev.files.set(direct.path, direct.bytes);
  const view = await buildView(session(dev), headers, [direct], depsOf([], { ports: [mine] }));
  const row = (path: string) => view.card_only.find((r) => r.card_path === path)!;
  assert.deepEqual(row('ports/mine.dkport').needed_by, [direct.path]);
  assert.equal(row('ports/theirs.dkport').for_firmware, FW_OTHER);
  assert.equal(row('ports/theirs.dkport').needed_by, undefined);
});

test('restart: RESTART, wait for the new boot report, then report what MODULES lists', async () => {
  const dev = new FakeDevice();
  dev.bootReports = true;
  dev.selection = ['modules/machine.dkm'];
  const events: TransferEvent[] = [];
  // a virtual clock: the boot wait polls every 500 ms of session time, which costs no wall time here
  let now = 0;
  const clock = {
    now: async () => now,
    pause: async (ms: number) => {
      now += ms;
    },
    pollMs: 500,
  };
  const out = await restartDevice(session(dev, { timeoutMs: 5, retries: 0, clock }), (e) => events.push(e));
  assert.deepEqual(out.loaded, ['mod:modules/machine.dkm']);
  assert.deepEqual(
    events.map((e) => e.event),
    ['restart', 'wait', 'done'],
  );
  assert.deepEqual(events.at(-1), { event: 'done', restarted: true, loaded: ['mod:modules/machine.dkm'] });
  // the old boot answered INFO first, then two requests got nothing, then the new boot's report; the log is never read
  assert.ok(dev.seen.filter((c) => c === 'INFO').length >= 2);
  assert.ok(!dev.seen.includes('LOG'));
  assert.equal(dev.boots, 2);
});

test('LIST by prefix pages through the matches; MKDIR makes a folder entry that a file replaces', async () => {
  const dev = new FakeDevice();
  const s = session(dev);
  await s.put('modules/a.dkm', dkm('a'));
  await s.put('samples/one.wav', new Uint8Array(1500).fill(1));
  await s.put('samples/two.wav', new Uint8Array(700).fill(2));
  await s.put('samples/three.wav', new Uint8Array(900).fill(3));
  await s.mkdir('samples/empty');
  await s.mkdir('samples/empty'); // exists: ok
  const under = await s.list('samples/');
  assert.deepEqual(
    under.map((e) => [e.path, e.size]),
    [
      ['samples/empty', 0],
      ['samples/one.wav', 1500],
      ['samples/three.wav', 900],
      ['samples/two.wav', 700],
    ],
  );
  assert.equal(under[0].hash, '0'.repeat(64));
  assert.equal((await s.list()).length, 5);
  await s.put('samples/empty/x.wav', new Uint8Array(512));
  assert.deepEqual(
    (await s.list('samples/empty')).map((e) => e.path),
    ['samples/empty/x.wav'],
  );
  await assert.rejects(s.mkdir('modules/a.dkm'), (e) => e instanceof DkError && e.status === 'E_PATH');
  await s.delete('samples/one.wav');
  assert.equal((await s.list('samples/')).length, 3);
});

test('the samples listing of a folder with many files pages through and carries the hashes; a truncated reply gives a short listing, never a wrong match', async () => {
  const dev = new FakeDevice();
  const s = session(dev);
  const file = (i: number): Prepared => {
    const stored = new Uint8Array(40 + i).map((_, k) => (k * 3 + i) & 255);
    return { name: `s${i}`, bytes: stored.subarray(0, stored.length - 16), stored, kind: 'native' };
  };
  const samples = openSamples('digikit', { session: s });
  for (let i = 0; i < 25; i++) await samples.put('d', file(i));
  const all = await samples.list('d');
  assert.equal(all.length, 25, 'every page was read (two entries per reply)');
  for (let i = 0; i < 25; i++) assert.equal(samples.sameOnDevice(file(i), all), true, `s${i}`);
  // the same size, other bytes
  const other = file(3);
  other.stored = other.stored.map((b, k) => (k === 20 ? b ^ 1 : b));
  assert.equal(samples.sameOnDevice(other, all), false);
  // a reply that has no entries while the total says more: the listing is short, and the files it lacks are not "the same"
  dev.pageSize = 0;
  const cut = await samples.list('d');
  assert.equal(cut.length, 0);
  assert.equal(samples.sameOnDevice(file(1), cut), false);
});

test('VERIFY of a range, and verifyFile in pieces', async () => {
  const dev = new FakeDevice();
  const s = session(dev);
  const data = new Uint8Array(5000).map((_, i) => (i * 7) & 255);
  await s.put('samples/a.wav', data);
  assert.equal(await s.verify('samples/a.wav'), fileHashHex(data));
  assert.equal(await s.verify('samples/a.wav', 1024, 2000), fileHashHex(data.subarray(1024, 3024)));
  assert.equal(await s.verifyFile('samples/a.wav', data, 1024), true);
  const other = data.slice();
  other[4999] ^= 1;
  assert.equal(await s.verifyFile('samples/a.wav', other, 1024), false);
  await assert.rejects(s.verify('samples/a.wav', 100, 10), (e) => e instanceof DkError && e.status === 'E_OFFSET');
  assert.equal(await s.verifyFile('samples/a.wav', new Uint8Array(0), 1024), false); // the file is not empty
});

test('session: the stock SoftwareVersion request is answered with the OS version string', async () => {
  const dev = new FakeDevice();
  dev.os = '1.17';
  const reply = await session(dev).rpc(2, new Uint8Array(), 100);
  assert.deepEqual(parseSoftwareVersion(reply), '1.17');
  await assert.rejects(session(new FakeDevice()).rpc(2, new Uint8Array(), 20), (e: DkError) => e.kind === 'timeout');
});
