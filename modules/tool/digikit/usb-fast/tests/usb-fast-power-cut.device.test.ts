import { BULK_STATUS } from '@digi/dk-session/gen_bulk';
import { BulkDeviceError } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { pokeKnob } from '@digi/regression/runtime/guest-mailbox.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { word } from '@digi/test-support';
import { ufSuite, SAMPLES, pattern, hashU32, hex } from './usb-fast-support.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: { where: 'patch_sets.device', contains: 'core/usb-bulk-audio' },
  modules: ['digikit/usb-fast'],
  patchSets: ['emulator', 'device'],
  sources: ['runtime/platform/usb-bulk/src/**/*', 'runtime/platform/usb-bulk-audio/src/**/*'],
  driverSubjects: [
    'packages/dk-session/src/bulk.ts',
    'packages/dk-session/src/bulk-select.ts',
    'packages/dk-session/src/emu-bulk-link.ts',
    'packages/dk-session/src/emu-usb-transport.ts',
    'packages/dk-session/src/process-bulk.ts',
  ],
  plusdrive: true,
});

/** A power cut in the middle of a bulk upload (the firmware's card writes cut by the store writer's knob): the old file or the new one, whole, and the next upload works. One cut per device (the plusdrive device: mid-data of a new file; the other: a tear of header B, with an uncut upload as the control); the matrix of cuts is in the file-write cut and +Drive write tests. */

ufSuite('power cut', ({ dt2, firmwareOnly, rig, rp, baseCard, state, expectFile, unchanged, connect }) => {
  test('a power cut in the middle of a bulk upload leaves the old file or the new one, whole, and the next upload works', async () => {
    const data = pattern(50_000, 31);
    // DN2 and ST: the number of card writes of one upload, from a boot of its own (the last write is header A, the one before it header B)
    let writes = 0;
    if (!dt2) {
      const dk = await rig.pausedBoot(await baseCard());
      const bulk = await connect(dk);
      await bulk.session.put(SAMPLES, rp('Cut/cut.bin'), data, { expected: hashU32(data, dt2) });
      writes = await word(rig.session, planSymbol(rig.plan, 'DKRT_UPLOAD_WRITES'));
      expect(writes, 'card writes of an upload').toBeGreaterThan(3);
    }
    // One cut per device, and an uncut control upload on the store-writer device: the cut matrix (every card write of an upload, the tear of each header, the replace between delete and rename) is the file-write cut
    // tests' (runtime/core/tests/transfer/upload-faults.device.test.ts on the store writer, runtime/platform/plusdrive-write/tests/plusdrive-write-cuts.device.test.ts on
    // the plusdrive writer); this test proves only that the bulk path leaves the old file or the new one, whole, and that the next bulk upload works.
    // [label, knobs, replace, the new file is at the destination afterwards, the upload is refused with E_WRITE, runs on a firmware-only device]
    const cases: [string, Record<string, number>, boolean, boolean, boolean, boolean][] = dt2
      ? [['mid-data of a new file', { DKRT_PD_CUT: 1 }, false, false, true, false]]
      : [
          ['no cut', {}, true, true, false, false],
          ['a tear of header B', { DKRT_UPLOAD_TEAR: writes - 1 }, true, false, true, true],
        ];
    // a firmware-only device keeps the cases that depend on its card store geometry and header A/B recovery: the tear of header B
    const run = firmwareOnly ? cases.filter((c) => c[5]) : cases;
    if (firmwareOnly) expect(run.length, 'the firmware-only cases').toBeGreaterThan(0);
    for (const [k, [label, knobs, replace, fresh, refused]] of run.entries()) {
      const target = replace ? 'old.bin' : 'Cut/cut.bin';
      const dk = await rig.pausedBoot(await baseCard());
      const bulk = await connect(dk, { timeoutMs: 20_000 });
      const before = (await state(dk, `pc${k}a`)).files;
      for (const [name, value] of Object.entries(knobs)) await pokeKnob(rig.session, rig.plan, name, value);
      const r = await bulk.session
        .put(SAMPLES, rp(target), data, { replace, expected: hashU32(data, dt2) })
        .catch((e) => e);
      if (refused) {
        expect(r, `${label}: the upload fails`).toBeInstanceOf(BulkDeviceError);
        expect((r as BulkDeviceError).code, `${label}: with the firmware's write error`).toBe(BULK_STATUS.E_WRITE);
      } else expect(r, `${label}: no cut: the upload works`).toBe(hashU32(data, dt2));
      const cutCard = await rig.after(`pc${k}b`);
      const next = await rig.pausedBoot(cutCard);
      const bulk2 = await connect(next);
      const s = await state(next, `pc${k}c`);
      if (fresh) await expectFile(next, s, target, data, `${label}: the new file`);
      else if (replace) expect(s.files.get(target), `${label}: the old file`).toEqual(before.get(target));
      else if (dt2) {
        // a new file is written at its final name (core/plusdrive-write, no boot cleanup): at most that one file stays, without its hash
        const left = s.files.get(target);
        if (left) expect(left.hash, `${label}: the partial file is unhashed`).not.toBe(hex(data, true).slice(0, 8));
      } else expect(s.files.has(target), `${label}: nothing at the destination`).toBe(false);
      unchanged(before, s.files, [target, 'Cut/cut.bin']);
      // the next upload works, and the destination is as before it
      const more = pattern(9000, 41);
      await bulk2.session.put(SAMPLES, rp('after.bin'), more, { expected: hashU32(more, dt2) });
      const t = await state(next, `pc${k}d`);
      await expectFile(next, t, 'after.bin', more, `${label}: the next upload`);
      if (dt2 && !replace && !fresh) {
        // the next upload of the same name replaces the partial file and verifies
        await bulk2.session.put(SAMPLES, rp(target), data, { replace: true, expected: hashU32(data, dt2) });
        await expectFile(next, await state(next, `pc${k}e`), target, data, `${label}: the re-upload`);
      } else expect(t.files.get(target), `${label}: the destination is unchanged by it`).toEqual(s.files.get(target));
    }
  }, 3_600_000);
});
