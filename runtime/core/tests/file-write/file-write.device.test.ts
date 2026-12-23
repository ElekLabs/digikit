import { be32, fileHash, type DkSession } from '@digi/dk-session';
import { describe, expect, test } from 'vitest';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { sha } from '@digi/regression/runtime/upload-bytes.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { RING_SYMBOLS } from '@digi/regression/runtime/runtime-menu.ts';
import { SYSTEM_PACKAGE_STORE_PATH } from '@digi/regression/runtime/system-package.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({ modules: ['test/file-write', 'test/file-write-b'], plusdrive: true });

/**
 * Store file writes from a module (api 1.10: <dk/platform/file.h>, <dk/platform/io.h>, <dk/platform/hash32.h>). The fixture test/file-write starts an I/O job from a service
 * command: it writes a file of a known pattern, 4096 bytes a step, and reports what the job saw (tests/fixtures/modules/file-write).
 * Only what the firmware shows stays here: the job running in task steps, the MIDI task's E_CONTEXT, the big call. The write rules (replace, hashes, roots,
 * E_BUSY, the idle expiry, deferred files and their commits) are host tests in runtime/core/src/rs/src/store_tests.rs and storage/store_writer.rs.
 */

const CMD = 0x24; // START; +1 STATUS, +2 RELEASE, +3 CONTEXT. test/file-write-b answers the same commands at 0x28.
const CMD_B = 0x28;
const E_EXISTS = -18;
const E_CONTEXT = -19;
const E_STATE = -53;
const WRITE = 1; // correct hash4
const WRITE_NO_HASH = 4;
const HOLD = 3;
const SPIN = 7;
const STALE = 8;
const FOREIGN = 9;
const BIG_CALL = 10;
const pattern = (n: number) => Buffer.from(Uint8Array.from({ length: n }, (_, i) => (i * 7 + (i >> 8)) & 255));
const cstr = (s: string) => Buffer.concat([Buffer.from(s), Buffer.from([0])]);

for (const device of DEVICES) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} store file writes from an I/O job`, () => {
    const kit = cardRig(device, 'file-write', {
      dsp: 'zero',
      roots: RT,
      symbols: ['DKRT_MAILBOX', 'DKRT_CARD', ...RING_SYMBOLS],
      initial: () => ({ selection: [] }),
      project: true,
      uploads: true,
      relaxFs: true,
    });
    const spec = { modules: ['test/file-write', 'test/file-write-b'], selection: ['test/file-write', 'test/file-write-b'].map((id) => kit.mod(id).name) };
    const usb = <T>(rt: TestRuntime, run: (dk: DkSession) => Promise<T>) => kit.usb(rt, run);

    const start = async (rt: TestRuntime, kind: number, size: number, path: string, base = CMD) =>
      (await usb(rt, (dk) => dk.request(base, Buffer.concat([Buffer.from([kind]), be32(size), cstr(path)])))).status;
    const status = async (rt: TestRuntime, base = CMD) => {
      const r = await usb(rt, (dk) => dk.request(base + 1));
      const b = Buffer.from(r.body);
      return {
        state: b[0]!,
        create: b.readInt32BE(1),
        close: b.readInt32BE(5),
        abort: b.readInt32BE(9),
        job: b.readInt32BE(13),
        modHash: b.readUInt32BE(17),
        devHash: b.subarray(21, 25),
        steps: b.readUInt32BE(25),
        written: b.readUInt32BE(29),
        id: b.readInt32BE(33),
        aux: [b.readInt32BE(37), b.readInt32BE(41), b.readInt32BE(45)],
      };
    };
    /** Run the emulator until the job reaches `state` (1 running, 2 finished) and, when given, has written `written` bytes. */
    const until = async (rt: TestRuntime, state: number, written?: number, base = CMD) => {
      for (let i = 0; i < 100; i++) {
        await rt.ui.wait({ ms: 100, why: SETTLE });
        const s = await status(rt, base);
        if (s.state === state && (written === undefined || s.written === written)) return s;
      }
      throw new Error(`the job did not reach state ${state}`);
    };
    /** The store's files besides the module itself (the system package is one of them). */
    const files = async (rt: TestRuntime) =>
      new Map((await usb(rt, (dk) => dk.list())).filter((e) => !spec.selection.includes(e.path)).map((e) => [e.path, e]));
    const names = (m: Map<string, unknown>) => [...m.keys()].toSorted();
    /** The listing of a card that carries the system package. */
    const withPackage = (list: string[]) => [...list, SYSTEM_PACKAGE_STORE_PATH].toSorted();
    const boot = async (tag: string) => {
      const rt = await kit.load(tag, spec);
      expect((await bootInfo(rt.session, kit.plan)).results, 'both modules load').toEqual([0, 0]);
      return rt;
    };

    test('a file written by the module is in the store with its size and hash; a second create of it is E_EXISTS', async () => {
      const rt = await boot('write');
      const size = 3 * 4096 + 777; // several steps and a tail that is not a multiple of 512
      const data = pattern(size);
      const before = (await rt.session.client.status()).heartbeat.stall_count;
      expect(await start(rt, WRITE, size, 'data/sdk-a.bin'), 'the job is queued').toBe(0);
      const s = await until(rt, 2);
      expect([s.create > 0, s.close, s.job, s.written], 'created, closed, finished').toEqual([true, 0, 0, size]);
      expect(s.steps, 'one step per chunk and more').toBeGreaterThanOrEqual(5);
      const slot = Buffer.from(fileHash(data));
      const f = (await files(rt)).get('data/sdk-a.bin');
      expect(f?.size, 'LIST has the file with its size').toBe(size);
      expect(f?.hash, 'and the file hash of the pattern').toBe(sha(data));
      expect(s.devHash, 'file_close wrote the same hash').toEqual(slot.subarray(0, 4));
      expect(s.modHash, 'hash32_* in the module gives the file hash').toBe(slot.readUInt32BE(0));
      expect(await usb(rt, (dk) => dk.verify('data/sdk-a.bin')), 'VERIFY reads the card and agrees').toBe(sha(data));
      expect(Buffer.from((await usb(rt, (dk) => dk.read('data/sdk-a.bin', 4000, 600))).bytes)).toEqual(data.subarray(4000, 4600));

      expect(await start(rt, WRITE, size, 'data/sdk-a.bin')).toBe(0);
      const again = await until(rt, 2);
      expect([again.create, again.job], 'no overwrite: file_create says E_EXISTS').toEqual([E_EXISTS, E_EXISTS]);
      expect((await files(rt)).get('data/sdk-a.bin')?.hash, 'the file is as it was').toBe(sha(data));

      expect(await start(rt, WRITE_NO_HASH, 700, 'data/sdk-b.bin')).toBe(0);
      expect((await until(rt, 2)).close, 'a file without an expected hash').toBe(0);
      expect((await files(rt)).get('data/sdk-b.bin')?.hash).toBe(sha(pattern(700)));
      await rt.session.expectNoFault('SDK writes');
      expect((await rt.session.client.status()).heartbeat.stall_count, 'the I/O task did not stall the UI').toBe(before);
    }, 900_000);

    test('file_* is E_CONTEXT in the MIDI task, outside a step and while a step is running; a stale or another module\'s handle is E_STATE', async () => {
      const rt = await boot('context');
      const outside = await usb(rt, (dk) => dk.request(CMD + 3));
      expect([outside.status, Buffer.from(outside.body).readInt32BE(0)], 'file_create in the MIDI task, outside a step').toEqual([0, E_CONTEXT]);
      expect(await start(rt, SPIN, 4096, 'data/spin.bin')).toBe(0);
      let s = await status(rt);
      for (let i = 0; i < 50 && s.create <= 0; i++) {
        await rt.ui.wait({ ms: 100, why: SETTLE });
        s = await status(rt);
      }
      expect(s.create, 'the step made its file and spins with the session open').toBeGreaterThan(0);
      const handle = s.create;
      const ctx = Buffer.from((await usb(rt, (dk) => dk.request(CMD + 3, be32(handle)))).body);
      expect(ctx[4], 'the job is mid-step (its step is spinning)').toBe(1);
      expect([ctx.readInt32BE(0), ctx.readInt32BE(5), ctx.readInt32BE(9)], 'file_create, file_write and file_abort in the MIDI task').toEqual([
        E_CONTEXT,
        E_CONTEXT,
        E_CONTEXT,
      ]);
      expect((await status(rt)).state, 'the spinning job still has its session').toBe(1);

      expect((await usb(rt, (dk) => dk.request(CMD + 2))).status).toBe(0); // end the spin (one I/O task: a spinning step would hold the other module's job)
      const done = await until(rt, 2);
      expect([done.abort, done.job]).toEqual([0, 0]);

      // a job of the other module that uses the handle of a session of the first (the first job sleeps with its session open)
      expect(await start(rt, HOLD, 20000, 'data/held.bin')).toBe(0);
      const held = await until(rt, 1, 4096);
      expect(await start(rt, FOREIGN, held.create, 'x', CMD_B)).toBe(0);
      const other = await until(rt, 2, undefined, CMD_B);
      expect(other.aux, "another module's handle: file_write, file_close and file_abort say E_STATE").toEqual([E_STATE, E_STATE, E_STATE]);
      expect((await status(rt)).state, "and the first module's session is untouched").toBe(1);
      expect((await usb(rt, (dk) => dk.request(CMD + 2))).status).toBe(0);
      expect((await until(rt, 2)).abort).toBe(0);

      // a handle that was aborted is stale
      expect(await start(rt, STALE, 4096, 'data/stale.bin')).toBe(0);
      const stale = await until(rt, 2);
      expect(stale.aux, 'file_write, file_close and file_abort on a closed handle say E_STATE').toEqual([E_STATE, E_STATE, E_STATE]);
      expect(names(await files(rt)), 'nothing was stored').toEqual(withPackage([]));
      await rt.session.expectNoFault('E_CONTEXT');
    }, 900_000);

    test('one file_write call of 64 KiB and more completes', async () => {
      const rt = await boot('big');
      const size = 65536 + 700;
      const data = pattern(size);
      expect(await start(rt, BIG_CALL, size, 'data/big.bin')).toBe(0);
      const s = await until(rt, 2);
      expect([s.close, s.job, s.written], 'two calls: 65536 bytes (two 32 KiB writes inside) and the tail').toEqual([0, 0, size]);
      expect(s.steps, 'create, the 64 KiB call, the tail call, close').toBeLessThanOrEqual(6);
      expect((await files(rt)).get('data/big.bin')?.hash).toBe(sha(data));
      expect(await usb(rt, (dk) => dk.verify('data/big.bin'))).toBe(sha(data));
    }, 900_000);

  });
}
