import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, test } from 'vitest';
import { needPool } from '@digi/dk-session';
import { sha } from '@digi/regression/runtime/upload-bytes.ts';
import { listing, type Files } from '@digi/regression/runtime/card-store.ts';
import { pokeKnob } from '@digi/regression/runtime/guest-mailbox.ts';
import { word } from '@digi/test-support';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { systemPackageFiles } from '@digi/regression/runtime/system-package.ts';
import { deviceListing } from '@digi/regression/runtime/upload-kit.ts';
import { BATCH_N, BATCH_SIZE, PATH, REPLACE, SIZE, WRITE, batchPath, cutRig, oldModule, pattern, runBatch, runJob, shifted } from './power-loss-support.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({ modules: ['test/file-write'], plusdrive: true });

// An SDK write, replace and batch commit cut at one sampled card write each: the next boot reads the old store or the new one, whole, and plusdrive reads
// the same from the card (setup and the host sweep over every card write: power-loss-support.ts).

for (const device of DEVICES) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} SDK file writes: power loss`, () => {
    const rig = cutRig(device);

    test('a write torn at header B leaves the old store, read whole by the next boot', async () => {
      const { old, oldFile } = oldModule(rig, 'old.dkm');
      const mod = rig.mod('test/file-write');
      const moduleBytes = fs.readFileSync(mod.file);
      const base = await rig.card({
        name: 'cut-base',
        modules: [mod, { name: 'modules/old.dkm', file: oldFile }],
        selection: [mod.name],
      });
      const oldFiles: Files = { ...systemPackageFiles(), 'modules/old.dkm': old, [mod.name]: moduleBytes };
      const label = 'a tear of header B';
      const dk = await rig.pausedBoot(base);
      await pokeKnob(rig.session, rig.plan, 'DKRT_UPLOAD_TEAR', 6);
      const done = await runJob(rig, dk, SIZE, PATH);
      const writes = await word(rig.session, planSymbol(rig.plan, 'DKRT_UPLOAD_WRITES'));
      expect(done.job === 0, `${label}: the job is refused a write (status ${done.job}, ${writes} card writes counted)`).toBe(false);
      const card = await rig.after('sdkcut');
      const next = await rig.pausedBoot(card);
      expect(await deviceListing(next), `${label}: the next boot reads the store, whole`).toEqual(listing(oldFiles));
    }, 3_600_000);

    test('a replace cut after header B leaves the new file at the path, read whole by the next boot and by plusdrive', async () => {
      const { old, oldFile } = oldModule(rig, 'old-r.dkm');
      const prev = pattern(1500);
      const prevFile = path.join(rig.artifacts, 'prev.bin');
      fs.writeFileSync(prevFile, prev);
      const mod = rig.mod('test/file-write');
      const moduleBytes = fs.readFileSync(mod.file);
      const base = await rig.card({
        name: 'cut-replace-base',
        modules: [mod, { name: 'modules/old.dkm', file: oldFile }, { name: PATH, file: prevFile }],
        selection: [mod.name],
      });
      const oldFiles: Files = { ...systemPackageFiles(), 'modules/old.dkm': old, [mod.name]: moduleBytes, [PATH]: prev };
      const data = pattern(SIZE);
      const label = 'a cut after header B (header A is refused)';
      const dk = await rig.pausedBoot(base);
      await pokeKnob(rig.session, rig.plan, 'DKRT_UPLOAD_CUT', 6);
      const done = await runJob(rig, dk, SIZE, PATH, WRITE | REPLACE);
      expect(done.job === 0, `${label}: the replace is refused a write (status ${done.job})`).toBe(false);
      const card = await rig.after('sdkrcut');
      const want: Files = { ...oldFiles, [PATH]: data };
      const next = await rig.pausedBoot(card);
      expect(await deviceListing(next), `${label}: the next boot reads the new file, whole`).toEqual(listing(want));
      expect(await next.verify(PATH), `${label}: VERIFY of the file at the path`).toBe(sha(data));
      const view = await rig.view('sdkrcut-v');
      expect(listing(view.files), `${label}: plusdrive reads the same from the card ${view.head}`).toEqual(listing(want));
    }, 3_600_000);

    test('a batch commit torn at header B leaves the old store with the space of the pending files free', async () => {
      const { old, oldFile } = oldModule(rig, 'old-b.dkm');
      const mod = rig.mod('test/file-write');
      const moduleBytes = fs.readFileSync(mod.file);
      const base = await rig.card({ name: 'cut-batch-base', modules: [mod, { name: 'modules/old.dkm', file: oldFile }], selection: [mod.name] });
      const oldFiles: Files = { ...systemPackageFiles(), 'modules/old.dkm': old, [mod.name]: moduleBytes };
      const newFiles: Files = { ...oldFiles };
      for (let i = 0; i < BATCH_N; i++) newFiles[batchPath(i)] = shifted(BATCH_SIZE, i);

      // no cut: the number of card writes W of the whole job (the repair of header A, the data writes, the table, header B, header A)
      const first = await rig.pausedBoot(base);
      const usedBefore = needPool(await first.capacity(), 'core.store').used;
      const ref = await runBatch(rig, first);
      expect([ref.job, ref.commit], 'no cut: the job and its commit end ok').toEqual([0, 0]);
      const W = await word(rig.session, planSymbol(rig.plan, 'DKRT_UPLOAD_WRITES'));
      expect(W, 'at least the repair, N data writes, a table write and two headers').toBeGreaterThanOrEqual(BATCH_N + 4);
      const refCard = await rig.after('batch-ref');
      expect(await deviceListing(await rig.pausedBoot(refCard)), 'the whole batch is in the store').toEqual(listing(newFiles));

      const label = `a tear of header B (write ${W - 1})`;
      const dk = await rig.pausedBoot(base);
      await pokeKnob(rig.session, rig.plan, 'DKRT_UPLOAD_TEAR', W - 1);
      const done = await runBatch(rig, dk);
      expect(done.job === 0, `${label}: the job is refused a write (status ${done.job})`).toBe(false);
      const card = await rig.after('batchcut');
      const next = await rig.pausedBoot(card);
      expect(await deviceListing(next), `${label}: the next boot reads the old store`).toEqual(listing(oldFiles));
      expect(needPool(await next.capacity(), 'core.store').used, `${label}: the space of the pending files is free again`).toBe(usedBefore);
    }, 3_600_000);
  });
}
