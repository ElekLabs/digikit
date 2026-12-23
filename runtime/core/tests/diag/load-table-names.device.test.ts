import fs from 'node:fs';
import path from 'node:path';
import { expect } from 'vitest';
import { DkProf } from '@digi/dk-session/dkprof';
import { createLogNames } from '@digi/dk-session/log-names';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { resolveAddresses, readLoadTable } from '@digi/regression/runtime/addrmap.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { installModules } from '@digi/regression/runtime/module-install.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({ modules: ['digikit/debug', 'test/dyn-demo'], dkprofWasm: true });

/**
 * The load table names runtime and module addresses (docs/ADDRMAP.md), emulator only, one boot with a run-time module and the debug module.
 *  - Address map: the load table read from the runtime's module table names a function of the runtime (layer our, from the ship map `patchkit apply --addrmap` wrote for
 *    this image) and a function of the module (the module's own map, rebased by its load address): the module's `fini` address, which the runtime keeps in the same
 *    record, is the start of its `fini`. That module is the debug module: C names are kept in the map. The compiler's names of a Rust module are in a side file
 *    (docs/ADDRMAP.md), which the workbench does not read: it names the modules it compiled itself, and those are C.
 *  - Workbench Log pane ("Workbench"), over the dk-session path that a device uses too: the load table is read with PEEK of the debug module (`dk.peek`) at the symbol
 *    addresses of the image, dkprof.wasm decodes it, and the workbench's own `createLogNames` names the `fini` of a loaded module and a function of the runtime.
 *    Hardware proof is a later, explicit step.
 */
/** Loaded before the debug module, so that the module whose functions are named does not lie at the first load address. */
const OTHER = 'test/dyn-demo';
/** The `fini` of the debug module (modules/tool/digikit/debug/src). */
const FINI = 'fini';

runtimeTests('the load table names a runtime function and a loaded module function, and the workbench names them through PEEK of the debug module', async (runtime) => {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const device = session.options.device;
  const plan = await prepareRuntimePlan(session, liveArtifacts(session, 'load-table-names'), ['DKRT_STATE', 'DKRT_HOST_DIR', 'dyndsp_info']);
  const shipMap = path.join(session.runDir, `runtime-${device}.addrmap.json`);
  const moduleMap = moduleArtifact(device, DEBUG_MODULE).replace(/\.dkm$/, '.addrmap.json');
  expect(fs.existsSync(moduleMap), `${moduleMap}: run nx run ${DEBUG_MODULE}:pack`).toBe(true);
  // the debug module last: the boot wait reads its log
  await installModules(dk, [
    { id: OTHER, artifact: moduleArtifact(device, OTHER) },
    { id: DEBUG_MODULE, artifact: moduleArtifact(device, DEBUG_MODULE) },
  ], { device });

  const loads = await readLoadTable(session, plan, shipMap);
  expect(loads.map((l) => l.id)).toEqual([OTHER, DEBUG_MODULE]);
  const load = loads[1]!;
  expect(
    loads.map((l) => l.dspBase),
    'dyn-demo and the debug module have no DSP part',
  ).toEqual([undefined, undefined]);
  // 0: the module has none. A function may lie at the very start of the file, so its address may equal the load base
  expect(load.fini, 'the module has a fini function').toBeGreaterThanOrEqual(load.base);

  const runtimeFn = planSymbol(plan, 'dkrt_module');
  const [inRuntime, inModule, inside] = await resolveAddresses(
    [shipMap, moduleMap],
    loads,
    [runtimeFn, load.fini, load.fini + 4],
  );
  expect(inRuntime, 'a runtime function by name').toMatchObject({ name: 'dkrt_module', layer: 'our', offset: 0, module: null });
  expect(inModule, "the module's fini by name, rebased by the load address").toMatchObject({
    name: FINI,
    layer: 'our',
    offset: 0,
    module: DEBUG_MODULE,
    sym_addr: load.fini,
  });
  expect(inside, 'inside the function').toMatchObject({ text: `${FINI}+0x4` });
  const [other] = await resolveAddresses([shipMap, moduleMap], [{ id: DEBUG_MODULE, base: load.base + 0x1000 }], [load.fini]);
  expect(other!.name, 'a wrong load address does not name the module function').not.toBe(FINI);

  // the workbench names the same addresses through PEEK of the debug module
  const wasm = path.join(path.dirname(new URL(import.meta.url).pathname), '../../../../apps/web/public/dkprof.wasm');
  expect(fs.existsSync(wasm), `${wasm}: run nx run dkprof:wasm`).toBe(true);
  const prof = await DkProf.create(new Uint8Array(fs.readFileSync(wasm)));
  // the resident symbols the load table reads, as the ship map names them (a read with a host_id is a package static: the names find it through the host directory), and the index, which the module's entry below is read through
  const { reads } = prof.loadTable({ maps: [JSON.parse(fs.readFileSync(shipMap, 'utf8'))] }) as { reads: { symbol: string; host_id?: number }[] };
  const symbols = Object.fromEntries(
    [...new Set(reads.filter((r) => r.host_id === undefined).map((r) => r.symbol))].map((name) => [name, planSymbol(plan, name)]),
  );
  const names = createLogNames({
    prof: async () => prof,
    ship: async () => ({ ship: fs.readFileSync(shipMap, 'utf8'), symbols }),
    moduleMaps: async () => [fs.readFileSync(moduleMap, 'utf8')],
  });
  await names.refresh({ info: () => dk.info(), peek: (addr, len) => dk.peek(addr, len) });
  expect(names.unavailable(), 'the debug module is loaded: PEEK works').toBeUndefined();
  const resolve = names.resolve()!;

  const modules = await dk.modules();
  const slot = modules.find((m) => m.name === DEBUG_MODULE)!;
  expect(slot, 'the module is loaded').toBeDefined();
  // the module's fini: its entry keeps it (the index holds the entry's address; the module's `fini` is at +52 of the entry); the same table the workbench decoded names it
  const be32 = (b: Uint8Array) => Number(b.reduce((a, x) => a * 256 + x, 0));
  const entry = be32(await dk.peek(symbols.DKRT_INDEX! + 4 * slot.index, 4));
  const fini = be32(await dk.peek(entry + 52, 4));
  expect(fini).toBeGreaterThan(0);
  expect(resolve('cf', fini)).toBe(`${DEBUG_MODULE}: ${FINI}`);
  expect(resolve('cf', fini + 4)).toBe(`${DEBUG_MODULE}: ${FINI}+0x4`);
  expect(resolve('cf', planSymbol(plan, 'dkrt_module'))).toBe('dkrt_module');
  await session.expectNoFault('names');
});
