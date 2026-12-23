import fs from 'node:fs';
import path from 'node:path';
import { type DkModule,needPool,poolOf,type PoolEntry,hasCap } from '@digi/dk-session';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import type { PatchedSession } from '@digi/test-support/device/test-runtime';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { arenaBounds } from '@digi/regression/runtime/memory-cell.ts';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { installModules } from '@digi/regression/runtime/module-install.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { ofKind } from '@digi/regression/runtime/runtime-menu.ts';
import { prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { needsOf, parseDspSection, relocate } from '@digi/regression/runtime/dkm.ts';
import { dspBytes } from '@digi/regression/runtime/dsp-state.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { systemPackagePlacedBytes } from '@digi/regression/runtime/system-package.ts';
import { bootEntries, COUPLED_ROOTS, expectBoot, SYMBOLS, type Entry } from './capacity-helpers.ts';
import {
  ARENA_HDR,
  CODE,
  COLLECT_BLOCK,
  DKM_FIXTURE_HEADER,
  DSP_GRANULE,
  DSP_SLOT_BYTES,
  E_NOMEM,
  fullSetOnBoot,
  geometryOf,
  imagelessBlock,
  LOADED,
  moduleBlock,
  packageBlockBytes,
  RECORD_BYTES,
  stageFilePad,
  usageOf,
  type Geometry,
  type SynthSpec,
  type Want,
} from '@digi/regression/runtime/synth.ts';
import { packSynth } from '@digi/regression/runtime/packsynth.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'the real memory map: every limit filled to its last unit and the staging buffer size; the MODULES and CAPACITY ranges against the real arena and DSP area (Digitakt II)',
  dsp: 'sharc',
  modules: [
    'test/dyn-fx-gain',
    'core/services/fx',
    'digikit/debug',
    'digikit/probe',
    'digikit/remote',
    'test/dyn-dn2',
    'test/sine',
    'core/services/machines',
  ],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its debug service (log and panel hooks the test uses); its own behaviour is not asserted here',
    },
    { module: 'digikit/probe', reason: 'loaded as a module that logs in its init; the probe itself is not exercised' },
    {
      module: 'digikit/remote',
      reason: 'loaded as a module that registers early; the remote module itself is not exercised',
    },
    {
      module: 'core/services/machines',
      reason: 'loaded as the machine host the fixtures need; the machines service is not exercised here',
    },
  ],
  plusdrive: true,
});

/**
 * Capacity of the runtime on the real memory map (docs/plans/capacity-isolation.md; ledger docs/plans/ledgers/debug-card-safe.md, sections capacity,
 * inferred-needs; port of tools/patchkit/pk_digikit_capacity.py and tools/patchkit/pk_capacity.py). The pure limit logic is unit-tested in dkrt-sdk
 * (capacity.rs, sticky.rs); these tests load synthetic modules (`patchkit synth-dkm`) and real ones through the real loader:
 *
 * - full set: one module per limit takes it to the last unit (machine types, parameter and page rows, voice rows, the DSP area to its last whole granule,
 *   the arena to the last byte), and the next module of each kind is refused with the limit's own code. ColdFire only, then coupled with a real reference
 *   module whose DSP bytes in L2 are compared with its packed image.
 * - files and arena: a file of the staging buffer's size loads and one 4 bytes over does not (a repeated module name, E_LOADED, is a host test: `loader/tests.rs`); a bss that fills the arena, one above it.
 */

const E_FORMAT = -5;
const E_TOO_BIG = -13;

/** Pack the synthetic modules SPECS (with their wanted results) for the rig's device into the card entries. */
async function synthEntries(rig: CardRig, tag: string, mods: { spec: SynthSpec; want: Want }[]): Promise<Entry[]> {
  const dir = path.join(rig.artifacts, tag);
  const out: Entry[] = [];
  for (const [i, m] of mods.entries())
    out.push({ name: m.spec.name, file: await packSynth(rig.device, m.spec, dir, `${i}.dkm`), want: m.want });
  return out;
}

// ---- the full set: every limit used at once ------------------------------------------------------------------------------------

/** Every voice row has an owner, every machine type is in use, every row of CAPACITY is used up, and no whole DSP granule is free. */
function expectFull(
  g: Geometry,
  mods: DkModule[],
  cap: PoolEntry[],
  machines = true,
  dspLeft = 0,
) {
  // the DSP area is used to its last whole granule, but for the other range the services' DSP code leaves (`dspLeft` bytes, none on a card without services)
  const dspLargest = Math.max(dspLeft, DSP_GRANULE - 1);
  if (!machines) {
    expect(needPool(cap, 'core.dsp_area').largest, 'the DSP area has no whole granule left').toBeLessThan(DSP_GRANULE);
    return;
  }
  const owned = mods.reduce((n, m) => n | m.rows, 0);
  expect(owned, 'every voice row has an owner').toBe(2 ** g.machineRows - 1);
  expect(
    [...new Set(mods.flatMap((m) => m.types))].toSorted((a, b) => a - b),
    'every machine type is in use',
  ).toEqual(Array.from({ length: g.machineRows }, (_, i) => g.typeFirst + i));
  expect(
    ['machines.types', 'machines.voice_rows', 'machines.param_rows', 'machines.page_rows'].map((id) => needPool(cap, id).used),
    'CAPACITY counts every machine, voice, parameter and page row as used',
  ).toEqual([g.machineRows, g.machineRows, g.paramRows, g.pageRows]);
  expect(needPool(cap, 'core.dsp_area').largest, 'the DSP area is full but for the range the services leave').toBeLessThanOrEqual(dspLargest);
}

// Keep DSP transfers pending: zero mode advances SSI blocks and times out without a SHARC peer.
cardRigs('capacity, ColdFire only', { roots: RT, dsp: 'cold', symbols: SYMBOLS }, (rig) => {
  test(
    'full set: every limit is filled to its last unit and the next module of each kind is refused',
    async () => {
      await rig.first();
      const g = geometryOf(rig.device, rig.plan);
      // no machines or voices: they need machines.dks, whose DSP part this card never gets, so the cold card fills the DSP area and the arena;
      // the machine, voice, parameter and page rows are the coupled test's. F is sized by a boot of D.
      const set = await fullSetOnBoot(
        g,
        [],
        async (before) => {
          const probe = await synthEntries(rig, 'full-probe', before);
          const arena = needPool((await bootEntries(rig, 'full-probe', probe)).cap, 'core.arena');
          return { largest: arena.largest, free: arena.limit - arena.used };
        },
        { machines: false },
      );
      const entries = await synthEntries(rig, 'full', set);
      const got = await bootEntries(rig, 'full', entries);
      const mods = await expectBoot(rig, g, entries, got);
      expectFull(g, mods, got.cap, false);
      // V's and D's blocks and the arena copies of their DSP images (kept on a ColdFire-only rig) are in the arena; F leaves the `Collect` block of the load that follows
      // each module the boot refused keeps an image-less record, a block of its own taken from what F left: the boot report counts them
      const imageless = (got.info.count - mods.length) * imagelessBlock();
      expect(needPool(got.cap, 'core.arena').used, 'the arena is full but the block every load needs').toBe(
        g.arenaFree - COLLECT_BLOCK + imageless,
      );
      expect(needPool(got.cap, 'core.arena').largest, 'a free block is left for the next load').toBe(
        COLLECT_BLOCK - ARENA_HDR - imageless,
      );
    },
  );

  test(
    'no modules: the arena is whole (nothing used) and the system package has its own block, reported apart',
    async () => {
      await rig.first();
      const g = geometryOf(rig.device, rig.plan);
      const got = await bootEntries(rig, 'idle', []);
      await expectBoot(rig, g, [], got);
      expect(
        [needPool(got.cap, 'core.arena').limit, needPool(got.cap, 'core.arena').used, needPool(got.cap, 'core.arena').largest],
        'the arena has all its bytes free in one block: the package is not in it',
      ).toEqual([g.arenaBytes, 0, g.arenaBytes - ARENA_HDR]);
      expect(needPool(got.cap, 'core.package').limit, 'the limit is the claimed block length: the package need rounded to 16').toBe(packageBlockBytes());
      expect(needPool(got.cap, 'core.package').used, 'the package takes what its body header says: image, and the larger of bss and relocation table').toBe(systemPackagePlacedBytes());
    },
  );

  test(
    'files: a file of the staging buffer size loads with its whole image, 4 bytes more is E_TOO_BIG',
    async () => {
      await rig.first();
      const g = geometryOf(rig.device, rig.plan);
      const entries = await synthEntries(rig, 'files', [
        { spec: { name: 'cap/f-first' }, want: LOADED },
        { spec: { name: 'cap/f-exact', pad: stageFilePad(g.stageBytes), fill: 0xa5 }, want: LOADED },
        { spec: { name: 'cap/f-big', pad: stageFilePad(g.stageBytes, 4), oversize: true }, want: E_TOO_BIG },
      ]);
      expect(
        entries.map((e) => fs.statSync(e.file).size),
        'the fixtures are exactly the staging buffer size and 4 bytes over',
      ).toEqual([expect.any(Number), g.stageBytes, g.stageBytes + 4]);
      const got = await bootEntries(rig, 'files', entries);
      const mods = await expectBoot(rig, g, entries, got);
      expect(mods[1]!.cf_size, 'the module of the staging buffer size is in the arena with its whole image').toBe(
        g.stageBytes - DKM_FIXTURE_HEADER,
      );
      expect(
        needPool(got.cap, 'core.arena').used,
        'the arena holds the two loaded blocks and the image-less record of the refused file, nothing of its image',
      ).toBe(mods.reduce((n, m) => n + moduleBlock(m.cf_size), 0) + (got.info.count - mods.length) * imagelessBlock());
    },
  );

  test(
    'arena: filled to the last byte; a raw module, a DSP module and a bss as large as the arena are E_NOMEM, a bss above the arena is E_FORMAT',
    async () => {
      await rig.first();
      const g = geometryOf(rig.device, rig.plan);
      const fTotal = g.arenaFree - moduleBlock(CODE) - 16 - COLLECT_BLOCK; // the block of F is its payload rounded up and the header: it takes the rest but the `Collect` block
      const entries = await synthEntries(rig, 'arena', [
        { spec: { name: 'cap/a-r' }, want: LOADED },
        { spec: { name: 'cap/a-f', bss: fTotal - RECORD_BYTES - CODE }, want: LOADED },
        { spec: { name: 'cap/a-x' }, want: E_NOMEM },
        { spec: { name: 'cap/a-y', dsp: { image: 64 } }, want: E_NOMEM },
        { spec: { name: 'cap/a-z', bss: g.arenaBytes - 16 }, want: E_NOMEM },
        { spec: { name: 'cap/a-w', bss: g.arenaBytes + 4 }, want: E_FORMAT },
      ]);
      const got = await bootEntries(rig, 'arena', entries);
      const mods = await expectBoot(rig, g, entries, got);
      // the refused modules' image-less records take their blocks from what the loaded ones left
      const imageless = (got.info.count - mods.length) * imagelessBlock();
      expect(
        [needPool(got.cap, 'core.arena').used, needPool(got.cap, 'core.arena').largest, mods.reduce((n, m) => n + moduleBlock(m.cf_size), 0)],
        'the arena is in use but the block every load needs',
      ).toEqual([g.arenaFree - COLLECT_BLOCK + imageless, COLLECT_BLOCK - ARENA_HDR - imageless, g.arenaFree - COLLECT_BLOCK]);
      expect(
        [needPool(got.cap, 'core.dsp_area').used, poolOf(got.cap, 'machines.voice_rows')?.used ?? 0],
        'the refused DSP module left no range in the DSP area and no row',
      ).toEqual([0, 0]);
    },
  );
});

// ---- coupled: the reference module's DSP bytes, and the needs the runtime takes ------------------------------------------------

/**
 * The reference module of the full set: a module with DSP code and no DSP imports, so that its packed image can be relocated without the runtime's
 * import table (`relocate` of dkm.ts). Every machine module imports from the runtime; an effect does not.
 */
const REFERENCE = 'test/dyn-fx-gain';

// link: the one DSP read is the image the ColdFire sent over the code channel; no DSP code runs in this test
cardRigs('capacity, coupled', { dsp: 'link', roots: COUPLED_ROOTS, hold: true, symbols: SYMBOLS }, (rig) => {
  test(
    'full set behind a real module: the reference keeps its ranges and its DSP bytes in L2, every row is used up',
    async () => {
      await rig.first();
      const refFile = moduleArtifact(rig.device, REFERENCE);
      const g = geometryOf(rig.device, rig.plan);
      const [refNeeds] = await needsOf([refFile]);
      const refEntry: Entry = { name: REFERENCE, file: refFile, want: LOADED };
      let dspLeft = 0; // the free DSP range that the services' code leaves besides the largest one: no single module here fills both
      // the providers they need are loaded: D is sized by the free DSP area a boot of the reference, M and V leaves behind the services' DSP code, F by a boot of the reference, M, V and D
      const set = await fullSetOnBoot(
        g,
        [usageOf(refNeeds!)],
        async (before) => {
          const probe = await synthEntries(rig, 'coupled-probe', before);
          const arena = needPool((await bootEntries(rig, 'coupled-probe', [refEntry, ...probe])).cap, 'core.arena');
          return { largest: arena.largest, free: arena.limit - arena.used };
        },
        {
          dspHolesAfter: async (before) => {
            const probe = await synthEntries(rig, 'coupled-dsp-probe', before);
            const DSP_AREA = needPool((await bootEntries(rig, 'coupled-dsp-probe', [refEntry, ...probe])).cap, 'core.dsp_area');
            dspLeft = DSP_AREA.limit - DSP_AREA.used - DSP_AREA.largest;
            return { largest: DSP_AREA.largest, free: DSP_AREA.limit - DSP_AREA.used };
          },
        },
      );
      const entries: Entry[] = [refEntry, ...(await synthEntries(rig, 'coupled-full', set))];
      const got = await bootEntries(rig, 'coupled-full', entries);
      const mods = await expectBoot(rig, g, entries, got);
      expectFull(g, mods, got.cap, true, dspLeft);
      // the DSP part of every module is done: the arena holds the blocks of the modules only
      expect(needPool(got.cap, 'core.arena').used, 'the copies of the DSP images in the arena are freed').toBeLessThan(g.arenaFree);
      const ref = mods[0]!;
      const sec = parseDspSection(fs.readFileSync(refFile));
      const base = g.dspBase + ref.dsp_off;
      const want = relocate(sec, base);
      expect(
        await dspBytes(got.rt.session, base, want.length),
        "the reference's DSP bytes in L2 equal its packed image relocated at its range",
      ).toEqual(want);
    },
  );
});

// ---- MODULES and CAPACITY on a Digitakt II boot (was modules-capacity.device.test.ts) -------------------------------------------

/** MODULES (protocol command 3): after a boot with two modules with DSP code (dyn-dn2 and sine, then the debug module) the reply lists them with ranges
 * inside the arena and the DSP area, the contract bytes and version of the file and the assigned machine types; it is not logged as an UPLOAD event.
 * Paging by start index is a host test (`module_cmds.rs` `modules_pages_by_start_index_and_the_total_stays_the_loaded_count`). CAPACITY lists every kind with the device file's limit. */
async function expectModulesReply(runtime: PatchedSession): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const device = session.options.device;
  const plan = await prepareRuntimePlan(session, liveArtifacts(session, 'modules-capacity'), ['DKRT_STATE', 'DKRT_MEM']);
  const ids = ['test/dyn-dn2', 'test/sine', DEBUG_MODULE]; // the debug module last: it owns no machine
  await installModules(
    dk,
    ids.map((id) => ({ id, artifact: moduleArtifact(device, id) })),
    { device, session }, // the machines need machines.dks on the card, whose DSP part needs the SHARC
  );
  const info = await dk.info();
  expect(hasCap(info, 'MODULES') && hasCap(info, 'POOLS'), 'INFO sets the MODULES and POOLS capabilities').toBe(
    true,
  );
  const uploadsBefore = ofKind(await dk.readLog(), LOG_KIND.UPLOAD).length;
  const modules = await dk.modules();
  const [pl, xs] = modules as [(typeof modules)[0], (typeof modules)[0]];
  expect(modules.map((m) => [m.index, m.name])).toEqual(ids.map((id, i) => [i, id]));
  ids.slice(0, 2).forEach((id, i) => {
    const raw = fs.readFileSync(moduleArtifact(device, id));
    expect(modules[i]!.version, `${id}: the file's version`).toBe(raw.readUInt32BE(0x34));
    expect(modules[i]!.needs, `${id}: the runtime version it needs`).toBe(raw.readUInt32BE(0x30) & 0x7fffffff);
  });

  const cap = await dk.capacity();
  const [arenaLo, arenaHi] = await arenaBounds(session, plan);
  const disjoint = (a: [number, number], b: [number, number]) => a[0] + a[1] <= b[0] || b[0] + b[1] <= a[0];
  for (const m of modules) {
    expect(m.cf_size, `${m.name}: a ColdFire range`).toBeGreaterThan(0);
    expect(m.cf_base).toBeGreaterThanOrEqual(arenaLo);
    expect(m.cf_base + m.cf_size, 'the range lies inside the arena').toBeLessThanOrEqual(arenaHi);
  }
  expect(disjoint([pl.cf_base, pl.cf_size], [xs.cf_base, xs.cf_size]), 'the ColdFire ranges do not overlap').toBe(true);
  const arena = needPool(cap, 'core.arena');
  const arenaFree = arena.limit - arena.used;
  expect(arena.used, 'the arena use covers the modules').toBeGreaterThanOrEqual(
    modules.reduce((n, m) => n + m.cf_size, 0),
  );
  expect(arena.largest).toBeGreaterThan(0);
  expect(arena.largest).toBeLessThanOrEqual(arenaFree);

  const dsp = needPool(cap, 'core.dsp_area');
  expect(pl.dsp_len).toBeGreaterThan(0);
  expect(xs.dsp_len).toBeGreaterThan(0);
  expect(dsp.limit - dsp.used, 'the free DSP area leaves room').toBeGreaterThan(0);
  expect(dsp.largest).toBeGreaterThan(0);
  expect(dsp.largest).toBeLessThanOrEqual(dsp.limit - dsp.used);
  expect(disjoint([pl.dsp_off, pl.dsp_len], [xs.dsp_off, xs.dsp_len]), 'the DSP ranges do not overlap').toBe(true);

  const popcount = (n: number) => n.toString(2).replace(/0/g, '').length;
  expect([pl.types, xs.types], 'the lowest free machine types, in load order').toEqual([[16], [17]]);
  expect([popcount(pl.rows), popcount(xs.rows)], 'one voice row each').toEqual([1, 1]);
  for (const m of [pl, xs]) expect([m.faults, m.guard_off], `${m.name}: no guard fault`).toEqual([0, false]);

  const file = deviceProfile(device);
  const poolIds = [
    'core.modules',
    'core.arena',
    'core.stage',
    'core.dsp_area',
    'machines.types',
    'machines.voice_rows',
    'machines.param_rows',
    'machines.page_rows',
    'core.settings',
    'core.selection',
  ];
  const limits = Object.fromEntries(poolIds.map((id) => [id, needPool(cap, id).limit]));
  expect(limits, "CAPACITY lists the device file's limits").toMatchObject({
    'core.modules': file.limits.modules,
    'core.arena': arenaHi - arenaLo,
    'core.stage': file.limits.stage_bytes,
    'core.dsp_area': file.digikit.dsp_area_bytes - DSP_SLOT_BYTES, // window 0 starts with the slot block of core/dsp-link
    'machines.types': file.limits.machine_type_rows,
    'machines.voice_rows': file.limits.machine_rows,
    'machines.param_rows': file.limits.param_rows,
    'machines.page_rows': file.limits.page_rows,
    'core.settings': 16 * 512,
  });
  const used = Object.fromEntries(poolIds.map((id) => [id, needPool(cap, id).used]));
  expect(used, 'CAPACITY use agrees with MODULES: three modules, two voice rows and machine types').toMatchObject({
    'core.modules': 3,
    'core.selection': 3,
    'machines.voice_rows': 2,
    'machines.types': 2,
  });
  expect(used['machines.param_rows']).toBeGreaterThan(0);

  expect(ofKind(await dk.readLog(), LOG_KIND.UPLOAD), 'MODULES is not logged as an UPLOAD event').toHaveLength(
    uploadsBefore,
  );
  await session.expectNoFault('modules reply');
}

runtimeTests('MODULES and CAPACITY list the loaded modules, ranges, types and limits', expectModulesReply, {
  devices: ['dt2'],
  dsp: 'link',
});
