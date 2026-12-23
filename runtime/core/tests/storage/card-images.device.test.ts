import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileHashHex, needPool, type DkSession } from '@digi/dk-session';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { CMD, LOG_KIND, STATUS } from '@digi/dk-session/gen_proto';
import type { PatchedSession } from '@digi/test-support/device/test-runtime';
import { describe, expect, test } from 'vitest';
import { blob, statusOf } from '@digi/regression/runtime/upload-bytes.ts';
import {
  bootInfo,
  bootInfoLoaded,
  cardInfo,
  E_CARD_RO,
  E_INUSE,
  E_NOSTORE,
  E_RANGE,
  probeWrite,
  setSelection,
} from '@digi/regression/runtime/guest-mailbox.ts';
import { buildCard } from '@digi/regression/runtime/card-store.ts';
import { claimHeader, currentRecord, readSectors } from '@digi/regression/runtime/card-record.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { CARD_TIMEOUT, NONE, opStatuses } from '@digi/regression/runtime/debug-kit.ts';
import { cardStore, deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { liveCheck as check } from '@digi/regression/runtime/artifacts.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { logEvents, ofKind } from '@digi/regression/runtime/runtime-menu.ts';
import { SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { sectorOf, settingsMailbox } from '@digi/regression/runtime/project-kit.ts';
import { SYSTEM_PACKAGE_STORE_PATH } from '@digi/regression/runtime/system-package.ts';
import { byte, DELAY_MS, MODULE, ROUTE, settingsCase } from '../settings/settings-support.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "core-only boot cause, boot counter record, USB store replies and log events of the booted image on cards the emulated driver reports (blank, foreign, torn, small); the host hash against the runtime's on uploaded files, the booted image refusing to load a module whose card bytes changed, a version 3 card taking its first upload and keeping its selection after a restart, and the header B repair on a card with an older header B",
  modules: ['test/c-demo'],
  plusdrive: true,
});

/**
 * What a card with real bytes shows the booted image, on cards the emulated driver reports. The decisions are host tests: `fake_platform.rs` (range
 * refusals, blank claim, foreign, too small, torn claim, cut claim), `store_tests.rs` (foreign refuses store writes, ours without headers, blank header
 * pair rule, a flipped byte: E_SHA and VERIFY, a version 3 store is empty and the first upload makes version 4, cut sweeps), `settings_tests.rs` (a store
 * that overlaps the settings area), the loader's tests (E_SHA ends a module's load), `dktransfer.test.ts` and `default-modules.test.ts`;
 * `patchkit-tools store dump` decoding is the unit tests of `storedump.rs`. These cases keep what the booted image shows: the core-only boot cause, the boot
 * counter record, the USB replies, the log events, the card writes seen from the emulated card, the refusal to load a module whose card bytes changed, a
 * version 3 card taking its first upload, and an older header B repaired on an upload.
 * Was card-safety (Python `run_card`, `run_card_small`, `run_card_torn`: 6a5bb1ed:tests/digikit/scenarios/card-safety.toml, card-small.toml,
 * c608bbf5:tests/digikit/scenarios/card-torn.toml), store-format and the oldcard case of settings-cards.
 */

const SECTOR = 512;
const MOD_PATH = 'modules/c-demo.dkm';
const sectorsOf = (n: number) => Math.ceil(n / SECTOR);
const padded = (b: Buffer) => Buffer.concat([b, Buffer.alloc(sectorsOf(b.length) * SECTOR - b.length)]);

/** The bytes the previous runtime left for one module: header A and B (version 3), a table of one entry with the file's SHA-256, the file at sector 2. */
function version3Store(device: 'dt2' | 'dn2', file: Buffer): Record<number, Buffer> {
  const { first, end } = cardStore(device);
  const headerB = deviceProfile(device).card.store.header_b_sector;
  const entry = Buffer.alloc(256);
  entry.write(MOD_PATH, 0);
  entry.writeUInt32BE(2, 160);
  entry.writeUInt32BE(file.length, 164);
  createHash('sha256').update(file).digest().copy(entry, 168);
  const table = padded(entry);
  const head = Buffer.alloc(SECTOR);
  head.write('DKST', 0);
  [3, 1, 1, 1, zlib.crc32(table), 1, 2 + sectorsOf(file.length), end - first].forEach((v, i) =>
    head.writeUInt32BE(v >>> 0, 4 + 4 * i),
  );
  head.writeUInt32BE(zlib.crc32(head.subarray(0, 508)), 508);
  return { [first]: head, [headerB]: head, [first + 1]: table, [first + 2]: padded(file) };
}

const E_PROTO = STATUS.find(([, name]) => name === 'E_PROTO')![0];

const MOD = 'modules/a.dkm';
const STRAY = 100; // relative sector of the foreign bytes
const PAT = Buffer.from(Array.from({ length: 512 }, (_, i) => (i * 7 + 3) & 0xff)); // neither all 0x00 nor all 0xFF
const { SAFE_CORE_ONLY, CORE_MISSING } = BOOT_LEVEL;

/**
 * A boot of `card`, a card whose store holds no readable system package (a blank card, foreign bytes, a torn header): the boot is core-only, and its cause is `coreCause`
 * (CORE_MISSING for every card here: with no store header, or a card too small for the store, stage 1 finds no package file; a header that fails its checks would be CORE_UNREADABLE). It
 * counts nothing and writes nothing of its own, never reaches the runtime UI and keeps the stock firmware; the card check, the card-write function
 * and the store commands are core code and answer as before. Returns the boot info; the run is paused for the protocol calls.
 */
async function coreOnlyBoot(h: CardRig, card: string, coreCause: number = CORE_MISSING) {
  const rt = await h.boot(card);
  const info = await h.ready(true);
  expect(info, 'the boot is core-only: the card holds no package').toMatchObject({ safe: 1, reason: SAFE_CORE_ONLY, coreCause });
  await rpc(rt.session, 'run.mode', { mode: 'paused' });
  return { rt, info, usb: <T>(run: (dk: DkSession) => Promise<T>) => h.usb(rt, run) };
}

cardRigs(
  'card safety',
  {
    devices: ['dt2'],
    dsp: 'zero',
    uploads: true,
    relaxFs: true, // the card carries the firmware's own writes: no filesystem check on the next boot
    roots: RT,
    symbols: CARD_SYMBOLS,
  },
  (h) => {
    const { first, end } = cardStore(h.device);

    test(
      'a blank card works as before and the card-write function refuses every write outside the store range',
      async () => {
        // A blank card has no store and so no package: the boot is core-only, it counts nothing and writes nothing.
        const { rt, usb } = await coreOnlyBoot(h, await h.card({ systemPackage: false }));
        const { session } = rt;
        const check = async () => cardInfo(session, h.plan);
        expect(await check(), 'the check found the range blank; nothing refused, claimed or written').toMatchObject({
          stateName: 'blank',
          firstNonblank: NONE,
          refused: 0,
          claims: 0,
          writes: 0,
        });
        expect(await h.storeWrites(), 'a core-only boot writes nothing in the store range').toEqual([]);
        // the full list of sizes and places is `every_write_outside_the_store_is_refused_for_range_and_counted_whatever_its_size` (fake_platform.rs)
        const bad: [number, number][] = [
          [first - 1, 512],
          [end, 512],
        ];
        const results: number[] = [];
        for (const [sector, n] of bad) results.push(await probeWrite(session, h.plan, sector, n));
        expect(results, 'a write outside the range is E_RANGE').toEqual(bad.map(() => E_RANGE));
        expect(await check(), 'the refusals are counted and wrote nothing').toMatchObject({
          refused: bad.length,
          refusedRange: bad.length,
          stateName: 'blank',
          writes: 0,
        });

        expect(await setSelection(session, h.plan, [MOD])).toBe(0);
        const recs = await h.records();
        expect(recs[0], 'two record sectors are written, no store header').not.toBeNull();
        expect(recs[0]).toEqual(recs[1]);
        // the selection write makes the record: sequence 1, no boot counter, both copies (two writes)
        expect(currentRecord(recs), 'the selection is in the record').toMatchObject({ seq: 1, counter: 0, paths: [MOD], flags: 0 });
        expect(await check(), 'the area is ours, no claim').toMatchObject({ stateName: 'ours', claims: 0, writes: 2 });

        const events = await usb((dk) => logEvents({ ...rt, dk }, h.plan));
        const checks = ofKind(events, LOG_KIND.CARD_CHECK);
        const refused = ofKind(events, LOG_KIND.CARD_REFUSED);
        expect(checks, 'the card check (blank) is no error event').toHaveLength(1);
        expect(checks[0]!.args[0]).toBe(2);
        expect(checks[0]!.flags & 1).toBe(0);
        expect(refused, 'one event per refused write').toHaveLength(bad.length);
        for (const e of refused) {
          expect(e.flags & 1, 'an error event').toBe(1);
          expect(e.args[2], 'reason: outside the range').toBe(1);
        }
      },
    );

    test(
      'a selection record and foreign bytes in both headers: the card is ours, the store is no store',
      async () => {
        const headerB = deviceProfile(h.device).card.store.header_b_sector;
        // (a valid record alone makes the area ours: fake_platform.rs and store_tests.rs; the upload on it: `an_ours_card_without_headers_is_an_empty_store_for_the_list_and_the_figures` (store_tests.rs))
        // foreign bytes in header A and B: the store is somebody's data
        const { rt, usb } = await coreOnlyBoot(h, await h.card({ selection: [], foreign: { [first]: PAT, [headerB]: PAT }, systemPackage: false }));
        const ci = await cardInfo(rt.session, h.plan);
        expect(ci.stateName, 'the card counts as ours').toBe('ours');
        await usb(async (dk) => {
          expect(await opStatuses(dk, ['begin', 'delete', 'list'])).toEqual([E_NOSTORE, E_NOSTORE, E_NOSTORE]);
          await dk.request(CMD.DATA, Buffer.alloc(14)); // DATA with no upload open: E_STATE, nothing staged
        });
        // The card holds a record (seq 1, counter 0). The store is no store, so no package can load: the boot is core-only and counts nothing. No write at all.
        expect(currentRecord(await h.records()), 'the record is as the card had it').toMatchObject({ seq: 1, counter: 0 });
        expect(await h.storeWrites(), 'nothing was written to the store range').toEqual([]);
      },
    );
  },
);

cardRigs(
  'card safety: foreign bytes',
  {
    devices: ['dt2'],
    uploads: true,
    roots: RT,
    symbols: CARD_SYMBOLS,
  },
  (h) => {
    test(
      'foreign bytes in the range make the card read-only: nothing written, no selection, no upload, the store commands answer E_NOSTORE',
      async () => {
        const { first } = cardStore(h.device);
        const { rt, usb } = await coreOnlyBoot(h, await h.card({ foreign: { [first + STRAY]: PAT }, systemPackage: false }));
        const { session } = rt;
        const hash = zlib.crc32(PAT);
        expect(
          await cardInfo(session, h.plan),
          'the check names the first non-blank sector and its crc32',
        ).toMatchObject({
          stateName: 'foreign',
          firstNonblank: STRAY,
          hash,
        });

        const rSel = await setSelection(session, h.plan, [MOD]);
        expect(rSel, 'the selection write is E_CARD_RO (probe and range answers: fake_platform.rs)').toBe(E_CARD_RO);
        expect(await cardInfo(session, h.plan)).toMatchObject({ refused: 1, writes: 0 });
        expect(await h.records(), 'no selection record was written').toEqual([null, null]);

        const info = await usb((dk) => dk.info());
        expect(info.card_read_only, 'INFO says the card is read-only').toBe(true);
        expect(info.free_bytes, 'INFO has no free bytes on a foreign area').toBe(0);
        expect(await usb((dk) => opStatuses(dk, ['list'])), 'LIST answers E_NOSTORE: a foreign area is no store').toEqual([E_NOSTORE]);
        expect(await usb((dk) => opStatuses(dk, ['begin', 'delete', 'clear']))).toEqual([E_INUSE, E_INUSE, E_INUSE]);

        const checks = ofKind(await usb((dk) => logEvents({ ...rt, dk }, h.plan)), LOG_KIND.CARD_CHECK);
        expect(checks, 'the log reports what the check found').toHaveLength(1);
        expect(checks[0]!.flags & 1, 'an error event').toBe(1);
        expect(checks[0]!.args.slice(0, 3)).toEqual([3, STRAY, hash]);
        expect(await h.storeWrites(), 'the runtime wrote nothing in the store range').toEqual([]);
      },
    );
  },
);

cardRigs(
  'card safety: torn sectors',
  { dsp: 'zero', uploads: true, roots: RT, symbols: CARD_SYMBOLS },
  (h) => {
  const headerB = deviceProfile(h.device).card.store.header_b_sector;
  const claim = claimHeader(h.device);
  const torn = Buffer.concat([claim.subarray(0, 256), Buffer.alloc(256)]); // the cut came after half the sector

  test(
    "header B torn by the claim's first write, header A blank: the card reads blank, an upload answers E_NOSTORE and writes nothing; CLEAR recovers it",
    async () => {
      const { rt, usb } = await coreOnlyBoot(h, await h.card({ foreign: { [headerB]: torn }, systemPackage: false }));
      // The check read the area blank (the torn header B counts as blank); the boot is core-only and writes nothing, so the area stays blank. The torn
      // header is still no store: the upload answers E_NOSTORE and no header or data sector is written.
      expect((await cardInfo(rt.session, h.plan)).stateName).toBe('blank');
      expect(await statusOf(() => usb((dk) => dk.put('modules/b.dkm', blob(3_000, 31))))).toBe(E_NOSTORE);
      expect(await h.storeWrites(), 'nothing written in the store range').toEqual([]);
      expect(await statusOf(() => usb((dk) => dk.clear())), 'CLEAR').toBe(0);
      expect(await statusOf(() => usb((dk) => dk.put('modules/b.dkm', blob(3_000, 31)))), 'the next upload commits').toBe(0);
      expect((await usb((dk) => dk.list())).map((e) => e.path)).toContain('modules/b.dkm');
    },
  );
});

// A card smaller than the store area (the emulator's `small` identity reports 0x3B0000 sectors, below the area of both devices): no store.
cardRigs(
  'card-small',
  {
    initial: 'small',
    relaxFs: true,
    env: { DIGI_CARD_IDENTITY: 'small' },
    uploads: true,
    roots: RT,
    symbols: CARD_SYMBOLS,
  },
  (h) => {
    test(
      'a card smaller than the store area has no store: nothing is read or written there and uploads answer E_NOSTORE',
      async () => {
        const info = await h.ready(true);
        const { session, dk } = h.runtime;
        expect(
          await cardInfo(session, h.plan),
          'the check says too small; nothing refused, claimed or written',
        ).toMatchObject({
          stateName: 'too small',
          refused: 0,
          claims: 0,
          writes: 0,
        });
        expect(info, 'a card with no store holds no package: the boot is core-only').toMatchObject({ safe: 1, reason: SAFE_CORE_ONLY, coreCause: CORE_MISSING });

        const checks = ofKind(await logEvents(h.runtime, h.plan), LOG_KIND.CARD_CHECK);
        expect(checks, 'one error event for the check (state too small)').toHaveLength(1);
        expect(checks[0]!.flags & 1).toBe(1);
        expect(checks[0]!.args[0]).toBe(5);

        await dk.info();
        expect(
          await opStatuses(dk, ['begin', 'delete', 'mkdir', 'clear', 'list']),
          'every store command is E_NOSTORE',
        ).toEqual(Array(5).fill(E_NOSTORE));

        // the stock firmware formats this blank card (writes below the store area), so only the store range is checked
        expect(await h.storeWrites(), 'the runtime wrote nothing in the store range').toEqual([]);
      },
    );
  },
);

cardRigs(
  'store format 4',
  { dsp: 'zero', uploads: true, relaxFs: true, roots: RT, symbols: CARD_SYMBOLS },
  (h) => {
    const store = cardStore(h.device);
    /** The modules the runtime reports loaded (protocol calls run on the paused daemon). */
    const names = async (rt: PatchedSession) => (await h.usb(rt, (dk) => dk.modules())).map((m) => m.name);
    const demo = h.mod('test/c-demo');
    const bytes = () => fs.readFileSync(demo.file);

    test(
      'a flipped byte on the card: VERIFY reports it and the module is not loaded',
      async () => {
        const good = bytes();
        let rt: PatchedSession = await h.load('hash-good', { modules: [demo], selection: [demo.name] });
        expect(await bootInfoLoaded(rt.session, h.plan), 'the builder\'s hash is the runtime\'s: the module loads').toMatchObject({
          count: 1,
          loaded: 1,
          safe: 0,
        });
        check('VERIFY of the module equals the host hash', (await h.usb(rt, (dk) => dk.verify(demo.name))) === fileHashHex(good));
        // a second file, as a sample is: uploaded by the host over the protocol, verified, listed
        const sample = blob(5000, 9);
        expect(await statusOf(() => h.usb(rt, (dk) => dk.put('samples/s', sample)))).toBe(0);
        check('VERIFY of an uploaded file equals the host hash', (await h.usb(rt, (dk) => dk.verify('samples/s'))) === fileHashHex(sample));
        expect((await h.usb(rt, (dk) => dk.list())).find((e) => e.path === 'samples/s')?.hash).toBe(fileHashHex(sample));
        const after = await h.after('good');
        const ls = (await h.ls('good')).entries;
        const abs = (p: string) => store.first + ls.find((e) => e.path === p)!.firstSector;

        // flip one byte of the module on the card (the load's E_SHA and VERIFY of the flipped bytes: `store_tests.rs`, the loader's tests)
        const flipped = (p: string, at: number) => {
          const s = Buffer.from(readSectors(after, abs(p), 1));
          s[at] = s[at]! ^ 0x10;
          return s;
        };
        rt = await h.load('hash-bad', {
          base: after,
          foreign: { [abs(demo.name)]: flipped(demo.name, 300) },
        });
        const badModule = Buffer.from(good);
        badModule.writeUInt8(badModule.readUInt8(300) ^ 0x10, 300);
        check('VERIFY of the module says what the card holds now', (await h.usb(rt, (dk) => dk.verify(demo.name))) === fileHashHex(badModule));
        check('and that is not the host hash', fileHashHex(badModule) !== fileHashHex(good));
        const info = await bootInfoLoaded(rt.session, h.plan);
        expect(info, 'the selected module is not loaded').toMatchObject({ count: 1, loaded: 0 });
        expect(info.results, 'its load fails the hash check (E_SHA)').toEqual([-4]);
        expect(await names(rt), 'no module is registered').toEqual([]);
      },
    );

    test(
      'flash scenario: a version 3 store counts as empty, so the boot is core-only; the first upload makes a version 4 store and a restart keeps it',
      async () => {
        const file = bytes();
        const v3 = version3Store(h.device as 'dt2' | 'dn2', file);

        // boot: a version 3 store holds no package, so the boot is core-only (no runtime UI); the old store is no store (the card's reading of it: `store_tests.rs`)
        const card = await h.card({ selection: [MOD_PATH], foreign: v3, systemPackage: false });
        let rt: PatchedSession = await h.boot(card);
        expect(await h.ready(true), 'the boot is core-only: the package is missing, nothing is loaded').toMatchObject({
          safe: 1,
          reason: SAFE_CORE_ONLY,
          coreCause: CORE_MISSING,
          loaded: 0,
        });
        await rpc(h.session, 'run.mode', { mode: 'paused' });
        expect((await cardInfo(rt.session, h.plan)).stateName, 'the card is ours').toBe('ours');
        expect(await h.usb(rt, (dk) => dk.list()), 'LIST is empty').toEqual([]);
        expect(await statusOf(() => h.usb(rt, (dk) => dk.modules())), 'MODULES is refused in the core-only boot').toBe(E_PROTO);

        // the first upload makes a version 4 store, which the plusdrive reader reads off the card
        expect(await statusOf(() => h.usb(rt, (dk) => dk.put(MOD_PATH, file))), 'the upload works').toBe(0);
        expect((await h.view('v4-first')).head, 'the card holds a version 4 store').toContain('version=4');

        // a restart: still core-only (no package); the version 4 store is read whole and the module is not loaded
        rt = await h.restart(rt, { coreOnly: true });
        expect(await h.ready(true), 'the next boot is core-only too').toMatchObject({ safe: 1, reason: SAFE_CORE_ONLY, coreCause: CORE_MISSING, loaded: 0 });
        await rpc(h.session, 'run.mode', { mode: 'paused' });
        expect((await h.view('v4-restart')).head, 'the version 4 store is kept').toContain('version=4');
      },
      CARD_TIMEOUT * 2,
    );
  },
);

for (const device of DEVICES) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]}: older header B`, () => {
    const { s, headerB, first, sectors, kit, written } = settingsCase(device);

    test('a card with the older header B at sectors - 3 boots, keeps its selection and repairs the header copy on an upload', async () => {
      const mod = kit.mod(MODULE); // the module in the store's kind layout (the path the card rig writes)
      const dir = path.join(kit.artifacts, 'newlayout');
      fs.mkdirSync(dir, { recursive: true });
      const newLayout = await buildCard(device, {
        dir,
        modules: [mod],
        selection: [mod.name],
      });
      const hdrA = sectorOf(newLayout, first);
      // the card as an older runtime left it: header A and a copy of it at sectors - 3 (the old header B), nothing at today's header B
      const rt = await kit.load('oldcard', {
        modules: [MODULE],
        selection: [mod.name],
        foreign: { [headerB]: Buffer.alloc(SECTOR), [first + sectors - 3]: hdrA },
      });
      const { session } = rt;
      const usb = <T>(run: (dk: DkSession) => Promise<T>) => kit.usb(rt, run);
      const info = await bootInfo(session, kit.plan);
      expect(
        [info.results, info.safe, info.count, info.seq],
        'the module of the selection loads, no safe mode, the selection is kept',
      ).toEqual([[0], 0, 1, 1]);
      const cap = await usb((dk) => dk.capacity());
      expect(needPool(cap, 'core.settings').limit).toBe(8192);
      expect(
        (await usb((dk) => dk.list())).map((e) => e.path).toSorted(),
        'the store reports its file and the package',
      ).toEqual([mod.name, SYSTEM_PACKAGE_STORE_PATH].toSorted());
      await settingsMailbox(session, kit.plan).put(ROUTE, byte(1));
      await rt.ui.wait({ ms: DELAY_MS + 500, why: SETTLE });
      expect(
        (await written()).filter((x) => x !== s.selA && x !== s.selB),
        "a settings write goes to copy A only (besides the selection record's boot counter)",
      ).toEqual([s.setA]);
      // an upload repairs the lagging header copy: header B is written at today's place, over free space
      await usb((dk) =>
        dk.put(
          't.bin',
          Uint8Array.from({ length: 768 }, (_, i) => i & 255),
        ),
      );
      const after = await kit.after('oldcard', session.cardPath);
      const hb = sectorOf(after, headerB);
      const ha = sectorOf(after, first);
      expect(hb.subarray(0, 4).toString(), 'header B at the new place').toBe('DKST');
      expect(hb.subarray(24, 28).equals(ha.subarray(24, 28)), 'a header of the same seq as A').toBe(true);
      expect((await usb((dk) => dk.list())).map((e) => e.path).toSorted(), 'the store lists both files and the package').toEqual(
        [mod.name, 't.bin', SYSTEM_PACKAGE_STORE_PATH].toSorted(),
      );
      kit.allowStoreWrites(await written());
    });
  });
}
