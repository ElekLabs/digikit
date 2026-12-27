import fs from 'node:fs';
import path from 'node:path';
import { type DkModule, hasCap, needPool, type PoolEntry } from '@digi/dk-session';
import { liveMemory } from '@digi/regression/runtime/memory-cell.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { systemPackagePlacedBytes } from '@digi/regression/runtime/system-package.ts';
import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { needsOf, parseDspSection, relocate } from '@digi/regression/runtime/dkm.ts';
import { dspBytes } from '@digi/regression/runtime/dsp-state.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { hasDspPart } from '@digi/regression/runtime/service-files.ts';
import { bootEntries, COUPLED_ROOTS, expectBoot, popcount, SYMBOLS, type Entry } from './capacity-helpers.ts';
import {
  ARENA_HDR,
  CODE,
  COLLECT_BLOCK,
  DKM_FIXTURE_HEADER,
  DSP_GRANULE,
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

/**
 * Capacity of the runtime on the real memory map (docs/plans/capacity-isolation.md; ledger docs/plans/ledgers/debug-card-safe.md, sections capacity,
 * inferred-needs). These tests load synthetic modules (`patchkit synth-dkm`) and a real one through the real loader:
 *
 * - arena (ColdFire only): the empty card's arena is whole; a file of the staging buffer's size loads with its whole image and 4 bytes more does not; the arena fills to the
 *   last byte and the next module is refused.
 * - full set (coupled): one module per limit takes it to the last unit (machine types, parameter and page rows, voice rows, the DSP area to its last whole granule), and the
 *   next module of each kind is refused with the limit's own code, behind a real reference module whose DSP bytes in L2 are compared with its packed image. The MODULES
 *   and CAPACITY replies of that boot are checked against the files and the device.
 *
 * The rules that need no firmware are tested where they live: the pure limits in dkrt-sdk (capacity.rs, sticky.rs); a bss above and of the whole arena, the staging size and a
 * refused DSP module in the loader's tests (`loader/tests/{arena_room,staging_size}.rs`, `assembly_tests/refused_dsp.rs`); the replies' format and paging in `module_cmds`.
 * The assembly tests (`refused_dsp.rs`, the client count in `sample_clients.rs`) read the firmware image and skip a device without it.
 */

const E_TOO_BIG = -13;

/** Pack the synthetic modules SPECS (with their wanted results) for the rig's device into the card entries. */
async function synthEntries(rig: CardRig, tag: string, mods: { spec: SynthSpec; want: Want }[]): Promise<Entry[]> {
  const dir = path.join(rig.artifacts, tag);
  const out: Entry[] = [];
  for (const [i, m] of mods.entries())
    out.push({ name: m.spec.name, file: await packSynth(rig.device, m.spec, dir, `${i}.dkm`), want: m.want });
  return out;
}

// ---- the arena: a ColdFire-only boot -------------------------------------------------------------------------------------------

// Keep DSP transfers pending: zero mode advances SSI blocks and times out without a SHARC peer.
cardRigs('capacity, ColdFire only', { roots: RT, dsp: 'cold', symbols: SYMBOLS }, (rig) => {
  test(
    'arena: whole with no modules; a file of the staging buffer size loads and 4 bytes more is E_TOO_BIG; filled to the last byte, the next module is E_NOMEM',
    async () => {
      // the first boot is of an empty card
      const empty = await rig.first();
      const g = geometryOf(rig.device, rig.plan);
      const info = await bootInfo(empty.session, rig.plan);
      const reply = await rig.usb(empty, async (dk) => ({ mods: await dk.modules(), cap: await dk.capacity() }));
      await expectBoot(rig, g, [], { rt: empty, info, ...reply });
      expect(
        [needPool(reply.cap, 'core.arena').limit, needPool(reply.cap, 'core.arena').used, needPool(reply.cap, 'core.arena').largest],
        'the arena has all its bytes free in one block: the package is not in it',
      ).toEqual([g.arenaBytes, 0, g.arenaBytes - ARENA_HDR]);
      expect(needPool(reply.cap, 'core.package').limit, 'the limit is the claimed block length: the package need rounded to 16').toBe(packageBlockBytes());
      expect(needPool(reply.cap, 'core.package').used, 'the package takes what its body header says: image, and the larger of bss and relocation table').toBe(systemPackagePlacedBytes());

      // the block of F is its payload rounded up and the header: it takes what R and the staging-size module leave but the `Collect` block
      const image = g.stageBytes - DKM_FIXTURE_HEADER;
      const fTotal = g.arenaFree - moduleBlock(CODE) - moduleBlock(image) - 16 - COLLECT_BLOCK;
      const entries = await synthEntries(rig, 'arena', [
        { spec: { name: 'cap/a-r' }, want: LOADED },
        { spec: { name: 'cap/f-exact', pad: stageFilePad(g.stageBytes), fill: 0xa5 }, want: LOADED },
        { spec: { name: 'cap/a-f', bss: fTotal - RECORD_BYTES - CODE }, want: LOADED },
        { spec: { name: 'cap/f-big', pad: stageFilePad(g.stageBytes, 4), oversize: true }, want: E_TOO_BIG },
        { spec: { name: 'cap/a-x' }, want: E_NOMEM },
      ]);
      expect(
        [entries[1]!, entries[3]!].map((e) => fs.statSync(e.file).size),
        'the fixtures are exactly the staging buffer size and 4 bytes over',
      ).toEqual([g.stageBytes, g.stageBytes + 4]);
      const got = await bootEntries(rig, 'arena', entries);
      const mods = await expectBoot(rig, g, entries, got);
      expect(mods[1]!.cf_size, 'the module of the staging buffer size is in the arena with its whole image').toBe(image);
      // the refused modules' image-less records take their blocks from what the loaded ones left
      const imageless = (got.info.count - mods.length) * imagelessBlock();
      expect(
        [needPool(got.cap, 'core.arena').used, needPool(got.cap, 'core.arena').largest, mods.reduce((n, m) => n + moduleBlock(m.cf_size), 0)],
        'the arena is in use but the block every load needs, and holds nothing of the refused files',
      ).toEqual([g.arenaFree - COLLECT_BLOCK + imageless, COLLECT_BLOCK - ARENA_HDR - imageless, g.arenaFree - COLLECT_BLOCK]);
    },
  );
});

// ---- the full set: every limit used at once ------------------------------------------------------------------------------------

/** Every voice row has an owner, every machine type is in use, every row of CAPACITY is used up, and no whole DSP granule is free. */
function expectFull(g: Geometry, mods: DkModule[], cap: PoolEntry[], dspLeft: number) {
  // the DSP area is used to its last whole granule, but for the other range the services' DSP code leaves (`dspLeft` bytes)
  const dspLargest = Math.max(dspLeft, DSP_GRANULE - 1);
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

// ---- coupled: the reference module's DSP bytes, and the needs the runtime takes ------------------------------------------------

/**
 * The reference module of the full set: a module with DSP code and no DSP imports, so that its packed image can be relocated without the runtime's
 * import table (`relocate` of dkm.ts). Every machine module imports from the runtime; an effect does not.
 */
const REFERENCE = 'test/dyn-fx-gain';

/** What MODULES says of each loaded module of the full set, against its file and the device's memory, and the CAPACITY rows that the full set leaves free. */
async function expectReplies(rig: CardRig, g: Geometry, entries: Entry[], mods: DkModule[], got: Awaited<ReturnType<typeof bootEntries>>) {
  const { session } = got.rt;
  const info = await rig.usb(got.rt, (dk) => dk.info());
  expect(hasCap(info, 'MODULES') && hasCap(info, 'POOLS'), 'INFO sets the MODULES and POOLS capabilities').toBe(true);
  const loaded = entries.filter((e) => e.want === LOADED);
  mods.forEach((m, i) => {
    const raw = fs.readFileSync(loaded[i]!.file);
    expect(
      [m.index, m.version, m.needs, m.faults, m.guard_off],
      `${m.name}: its index, the version and runtime need of its file, no guard fault`,
    ).toEqual([i, raw.readUInt32BE(0x34), raw.readUInt32BE(0x30) & 0x7fffffff, 0, false]);
    expect(m.cf_size, `${m.name}: a ColdFire range`).toBeGreaterThan(0);
    expect(m.dsp_len > 0, `${m.name}: a DSP range when its file has DSP code, none without`).toBe(hasDspPart(loaded[i]!.file));
  });
  const [ref, machines, voices] = [mods[0]!, mods[1]!, mods[2]!];
  expect([ref.name, machines.name, voices.name], 'the order of the set').toEqual([REFERENCE, 'cap/full-m', 'cap/full-v']);
  expect(machines.types, 'M takes the lowest free machine types').toEqual(
    Array.from({ length: machines.types.length }, (_, i) => g.typeFirst + i),
  );
  expect(popcount(voices.rows), 'each voice of V takes one row').toBe(g.machineRows - popcount(ref.rows));

  const arena = needPool(got.cap, 'core.arena');
  expect(arena.limit, 'the arena limit is the block the runtime claimed').toBe((await liveMemory(session, rig.plan)).arenaLen);
  expect(arena.used, 'the arena use covers the modules').toBeGreaterThanOrEqual(mods.reduce((n, m) => n + m.cf_size, 0));
  expect(arena.largest).toBeGreaterThan(0);
  for (const id of ['core.arena', 'core.dsp_area']) {
    const pool = needPool(got.cap, id);
    expect(pool.largest, `${id}: the largest range is free`).toBeLessThanOrEqual(pool.limit - pool.used);
  }
  expect(needPool(got.cap, 'core.settings').limit, 'the settings region: 16 sectors').toBe(16 * 512);
  await session.expectNoFault('modules reply');
}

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
      expectFull(g, mods, got.cap, dspLeft);
      await expectReplies(rig, g, entries, mods, got);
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
