import fs from 'node:fs';
import { hasCap } from '@digi/dk-session';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { expect } from 'vitest';
import type { PatchedSession } from '@digi/regression/test-runtime.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { arenaBounds } from '@digi/regression/runtime/memory-cell.ts';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { installModules } from '@digi/regression/runtime/module-install.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { ofKind } from '@digi/regression/runtime/runtime-menu.ts';
import { prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { DSP_SLOT_BYTES } from '@digi/regression/runtime/synth.ts';
import { needPool } from '@digi/dk-session';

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
  dsp: 'sharc',
});
