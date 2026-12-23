import fs from 'node:fs';
import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { claimedUnits, needsOf, recordBytesOf, registersUi } from '@digi/regression/runtime/dkm.ts';
import { needPool, poolOf } from '@digi/dk-session';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { neededServices, cardPortFile } from '@digi/regression/runtime/service-files.ts';
import { entry, nameHash } from '../../refusal/dkm-patch.ts';
import { block, geometryOf, LOADED, moduleBlock } from '@digi/regression/runtime/synth.ts';
import { bootEntries, COUPLED_ROOTS, expectBoot, popcount, SYMBOLS, type Entry } from '../capacity-helpers.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'the DSP area and range the real DSP loader places, the voice rows of the MODULES record and the arena of the modules the host card cannot hold equal the needs patchkit infers (full tier; the arena blocks of a module without DSP and its ledger claims are assembly_tests/inferred_needs.rs)',
  dsp: 'link',
  modules: [
    'digikit/probe',
    'digikit/remote',
    'test/commit-demo',
    'test/dyn-fx-gain',
    'test/dyn-dn2',
    'test/sine',
    'core/services/fx',
    'core/services/machines',
  ],
  incidental: [
    { module: 'digikit/probe', reason: 'loaded as a module that logs in its init; the probe itself is not exercised' },
    {
      module: 'digikit/remote',
      reason: 'loaded as a module that registers early; the remote module itself is not exercised',
    },
  ],
  plusdrive: true,
});

/** The arena of the providers of a module's services: their image blocks and the blocks of their keys tables (loader/role.rs). */
const providerArena = async (device: Parameters<typeof cardPortFile>[0], file: string) => {
  let sum = 0;
  let needsPort = false;
  for (const { service: name, moduleId } of neededServices([file])) {
    const service = moduleArtifact(device, moduleId);
    const [n] = await needsOf([service]);
    const bytes = fs.readFileSync(service);
    sum += n!.ARENA + block(bytes.readUInt32BE(0x94));
    // a service that names the firmware needs the port file, which loads once for all of them: its image and bss, and the block that keeps its table
    const named = entry(bytes, 1);
    for (let k = 0; k < named.count; k++) needsPort ||= bytes.readUInt32BE(named.at + 12 * k) === nameHash('port');
    void name;
  }
  if (needsPort) {
    const port = cardPortFile(device).file;
    const [n] = await needsOf([port]);
    sum += n!.ARENA + block(fs.readFileSync(port).readUInt32BE(0x94));
  }
  return sum;
};

/**
 * The needs that `patchkit needs` infers from a packed module's contents are what the runtime takes of each resource once the module is loaded:
 * the arena block, the DSP range, the voice, machine, parameter and page rows and the effect rows. The arena blocks of a module without a DSP section and the
 * units it claims in the ledger are checked in the host assembly tests (`assembly_tests/inferred_needs.rs`); what stays here needs the firmware: the DSP area
 * and range the DSP loader places, the voice rows of the MODULES record, and the modules the host card cannot hold (`test/commit-demo` has a DSP section; `digikit/probe` takes 16 bytes more arena
 * on the host than its needs name; `digikit/remote` needs a service the assembly card lacks). One boot per module: full tier.
 *
 * A module that needs a service file (machines.dks, fx.dks) also takes the arena of the provider the runtime loads with it: the provider's image block
 * (`patchkit needs` of the packed file) and the block that keeps its keys table (HOOKS, EXPORTS and SLOTS; loader/role.rs), and once the port file when a service needs it (its image and bss, and the block of its table). ARENA is compared with both added.
 */
const INFERRED_NEEDS_MODULES = [
  'digikit/probe',
  'digikit/remote',
  'test/commit-demo',
  'test/dyn-dn2',
  'test/dyn-fx-gain',
  'test/sine',
];
cardRigs('inferred needs', { dsp: 'link', roots: COUPLED_ROOTS, hold: true, full: true, symbols: SYMBOLS }, (rig) => {
  for (const id of INFERRED_NEEDS_MODULES)
    test(
      `${id}: the resources taken are the needs inferred from its contents`,
      async () => {
        await rig.first();
        const g = geometryOf(rig.device, rig.plan);
        const file = moduleArtifact(rig.device, id);
        const [n] = await needsOf([file]);
        const provided = await providerArena(rig.device, file);
        const entries: Entry[] = [{ name: id, file, want: LOADED }];
        const got = await bootEntries(rig, `needs-${id.replace(/\//g, '-')}`, entries);
        const mods = await expectBoot(rig, g, entries, got);
        // a service reports its pools only when the module needs it (the card holds the services a module needs): a pool of a service not loaded counts none
        // the DSP part is done: the arena holds the module's block only (the DSP image's copy is freed) and every row is in the registry
        const counted = [
          'machines.types',
          'machines.voice_rows',
          'machines.param_rows',
          'machines.page_rows',
          'fx.slots',
        ] as const;
        expect.soft(
          {
            'core.arena': needPool(got.cap, 'core.arena').used,
            'core.dsp_area': needPool(got.cap, 'core.dsp_area').used,
            ...Object.fromEntries(counted.map((id) => [id, poolOf(got.cap, id)?.used ?? 0])),
          },
          `taken (CAPACITY), inferred ${JSON.stringify(n)}`,
        ).toEqual({
          'core.arena': n!.ARENA + provided,
          'core.dsp_area': n!.DSP_AREA,
          ...Object.fromEntries(counted.map((id) => [id, claimedUnits(n!, id)])),
        });
        const rec = mods[0]!;
        // ARENA is the module's block (image, bss and its record at the tail; the settings part when it imports `dk_workbench_register`) and the record block its `init` keeps (`record_bytes`: the RES_RECORD_BYTES item of the USES entry in the tagged keys table, header pair 0x90/0x94)
        const records = recordBytesOf(fs.readFileSync(file));
        expect.soft(
          [moduleBlock(rec.cf_size, registersUi(fs.readFileSync(file))) + (records ? block(records) : 0), rec.dsp_len, popcount(rec.rows)],
          'the MODULES record: arena blocks (image, records), DSP range, voice rows',
        ).toEqual([n!.ARENA, n!.DSP_AREA, claimedUnits(n!, 'machines.voice_rows')]);
      },
    );
});
