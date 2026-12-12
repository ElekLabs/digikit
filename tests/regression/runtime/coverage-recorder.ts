import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { expect } from 'vitest';
import type { Device, Session } from '@digi/test-support';
import { buildProfile, type Part } from '@digi/workbench-core/profile/profile-artifact.ts';
import type { ModuleLoad } from './module-load.ts';
import type { Resolved } from './resolved-address.ts';
import { shipMapOf, type RuntimePlan } from './runtime-plan.ts';
import { serviceMapPath } from './service-files.ts';
import { COVERAGE_SERIES, RUNTIME_MODULE, encodeOffsets, isFunction, type MapEntry } from './coverage-profile.ts';
import { repoRoot } from '@digi/test-support';

/** Where a recorder writes: `DIGI_COVERAGE_OUT` from the repository root (the Nx task's declared output), else `out/coverage`. */
const outDir = () => path.resolve(repoRoot(), process.env.DIGI_COVERAGE_OUT ?? 'out/coverage');

const readEntries = (file: string): MapEntry[] =>
  (JSON.parse(fs.readFileSync(file, 'utf8')) as { entries: MapEntry[] }).entries;

/** The ColdFire functions of each module: the module of an entry of a pack's map, and the runtime for the ship map of the image. */
export function functionsByModule(shipMap: string, moduleMaps: string[]): Map<string, string[]> {
  const found = new Map<string, Set<string>>();
  for (const file of [shipMap, ...moduleMaps])
    for (const e of readEntries(file).filter(isFunction)) {
      const id = file === shipMap ? RUNTIME_MODULE : (e.module ?? RUNTIME_MODULE);
      (found.get(id) ?? found.set(id, new Set()).get(id)!).add(e.name);
    }
  return new Map([...found].map(([id, names]) => [id, [...names].sort()]));
}

/** The hits of one load generation with the load table that was current while it ran. */
export interface GenerationHits {
  loads: ModuleLoad[];
  hits: number[];
}

/** What `coverage.dump` returned (`EmuClient.coverageDump`). */
export interface Dump {
  generation: number;
  hits: number[];
  retired: { generation: number; hits: number[] }[];
}

/**
 * The groups of a window to resolve, each against the load table of its own generation. The running runtime's table is `current`; a replaced
 * runtime's is the last one read while it ran (`tables`, by generation). A replaced runtime with no table (it lived and died inside one window)
 * is `lost`: its hits are counted, never resolved against another generation's table.
 */
export function generationGroups(
  dump: Dump,
  tables: ReadonlyMap<number, ModuleLoad[]>,
  current: ModuleLoad[],
): { groups: GenerationHits[]; lost: { generations: number; insns: number } } {
  const groups: GenerationHits[] = [{ loads: current, hits: dump.hits }];
  const lost = { generations: 0, insns: 0 };
  for (const g of dump.retired) {
    const loads = tables.get(g.generation);
    if (loads) groups.push({ loads, hits: g.hits });
    else {
      lost.generations++;
      lost.insns += g.hits.length;
    }
  }
  return { groups, lost };
}

/** `patchkit addr` takes the addresses as arguments: stay far below the limit of the command line. */
const CHUNK = 4000;

/** What the recorder takes from addrmap.ts. */
interface Addrmap {
  readLoadTable(session: Session, plan: RuntimePlan, shipMap: string): Promise<ModuleLoad[]>;
  resolveAddresses(maps: string[], loads: ModuleLoad[], addrs: number[]): Promise<Resolved[]>;
}

/**
 * addrmap.ts runs `patchkit addr`, so a static import would put live patchkit (tools/nx/device-test-keys.mjs PATCHKIT_LIVE) into the closure of
 * every rig test and turn the key of each one patchkit-live. Only a coverage run needs it, and `DIGI_COVERAGE` is an input of every device key: a
 * run with the flag never shares a result with one without. The path is computed, so the key's import walk does not follow it, and patchkit-exec.ts
 * lets a coverage run spawn patchkit on a task that is not marked live.
 */
const addrmap = (): Promise<Addrmap> =>
  import(/* @vite-ignore */ path.join(repoRoot(), 'tests/regression/runtime/addrmap.ts')) as Promise<Addrmap>;

async function resolveAll(maps: string[], loads: ModuleLoad[], addrs: number[]): Promise<Resolved[]> {
  const { resolveAddresses } = await addrmap();
  const out: Resolved[] = [];
  for (let i = 0; i < addrs.length; i += CHUNK)
    out.push(...(await resolveAddresses(maps, loads, addrs.slice(i, i + CHUNK))));
  return out;
}

/**
 * Guest coverage of a run (`DIGI_COVERAGE=1`; docs/TESTING.md "Coverage"). The daemon records from boot (`Session.start`), so the hits hold the
 * start-up of the runtime, its services and modules, and survive the reloads of a reusable rig. At each case end (`RigHost.coverage`) this takes
 * the window of the case (`coverage.dump` with reset: the next case records from empty) and writes it as one `dk.profile/1`, series `coverage`: one raw row per
 * function the guest ran (`addr` the function's start, `count` the instructions of it that ran), and the names of the functions per module as an annotation.
 */
export function coverageRecorder(device: Device) {
  let cases = 0;
  const tables = new Map<number, ModuleLoad[]>();
  return {
    async endCase(session: Session, plan: RuntimePlan): Promise<void> {
      const shipMap = shipMapOf(plan);
      if (!shipMap) throw new Error('coverage: no address map for the image of this plan');
      const dump = await session.client.coverageDump(true);
      const startUsed = String(session.loadResult.start_used);
      const loads = await (await addrmap()).readLoadTable(session, plan, shipMap);
      // a replaced runtime is resolved with the table read while it ran: the table is kept by generation, as it is read at each case end
      const { groups, lost } = generationGroups(dump, tables, loads);
      tables.set(dump.generation, loads);
      const modulesOf = (table: typeof loads) =>
        table.flatMap((l) => {
          // the map of each loaded pack the test declares (an id with no pack, such as `port`, has none: its hits stay unresolved)
          try {
            const file = serviceMapPath(device, l.id.split('/').at(-1)!);
            return fs.existsSync(file) ? [file] : [];
          } catch {
            return [];
          }
        });
      const moduleMaps = [...new Set(groups.flatMap((g) => modulesOf(g.loads)))];
      const hits = groups.flatMap((g) => g.hits);
      const byFunction = new Map<string, { module: string; name: string; start: number; insns: number }>();
      // the instructions that ran, as offsets from the load address of their module (a line table of the module places them); the runtime has none
      const offsets = new Map<string, Set<number>>();
      let unresolved = lost.insns;
      for (const g of groups) {
        const resolved = g.hits.length ? await resolveAll([shipMap, ...modulesOf(g.loads)], g.loads, g.hits) : [];
        for (const r of resolved) {
          if (!r.name || r.sym_addr === null || r.layer !== 'our') {
            unresolved++;
            continue;
          }
          const load = g.loads.find((l) => r.addr >= l.base && r.addr < l.base + l.size);
          const module = load?.id ?? RUNTIME_MODULE;
          if (load) (offsets.get(module) ?? offsets.set(module, new Set()).get(module)!).add(r.addr - load.base);
          const key = `${module}\0${r.name}`;
          const have = byFunction.get(key) ?? { module, name: r.name, start: r.sym_addr, insns: 0 };
          have.insns++;
          byFunction.set(key, have);
        }
      }
      const hit = new Map<string, string[]>();
      for (const f of byFunction.values()) (hit.get(f.module) ?? hit.set(f.module, []).get(f.module)!).push(f.name);
      const test = expect.getState();
      const part: Part = {
        clock: {
          source: 'emu.cf.coverage',
          unit: 'insn',
          sampling:
            'decode cache miss: the first execution of an instruction since the window began; count is the distinct instructions of the function that ran',
        },
        raw: [...byFunction.values()].map((f) => ({
          cpu: 'cf',
          addr: f.start,
          count: f.insns,
          series: COVERAGE_SERIES,
        })),
        metrics: [
          { name: 'coverage.instructions', value: hits.length, unit: 'insn' },
          { name: 'coverage.unresolved', value: unresolved, unit: 'insn' },
          // a restored boot skips the runtime's init, which would show as never hit: the report flags a window that did not boot cold
          { name: 'coverage.cold_boot', value: startUsed === 'cold' ? 1 : 0, unit: 'bool' },
          // generations that lived and died inside one window have no table: the report flags the window
          { name: 'coverage.lost_generations', value: lost.generations, unit: 'count' },
        ],
        loss: [],
        overhead: [],
      };
      const profile = buildProfile({
        run: {
          id: `coverage-${device}-${++cases}`,
          target: device,
          case_id: test.currentTestName ?? `case-${cases}`,
          loads: {
            modules: loads.map((l) => ({
              id: l.id,
              base: l.base,
              size: l.size,
              fini: l.fini || undefined,
              dsp_base: l.dspBase,
            })),
          },
        },
        cf: part,
        extras: {
          annotations: [
            { series: COVERAGE_SERIES, start_used: startUsed },
            ...[...hit].map(([module, names]) => ({ series: COVERAGE_SERIES, module, hit: names.sort() })),
            ...[...offsets].map(([module, set]) => ({ series: COVERAGE_SERIES, module, insns: encodeOffsets(set) })),
          ],
          metrics: [],
        },
      });
      const dir = path.join(outDir(), device);
      fs.mkdirSync(dir, { recursive: true });
      const file = path.basename(test.testPath ?? 'run', '.device.test.ts');
      const name = test.currentTestName ?? `case-${cases}`;
      const slug = `${name.replace(/[^A-Za-z0-9]+/g, '-').slice(0, 60)}-${createHash('sha256').update(name).digest('hex').slice(0, 8)}`;
      fs.writeFileSync(path.join(dir, `${file}.${slug}.profile.json`), JSON.stringify(profile));
      // the functions of each module, once per device: what "never hit" is measured against
      const totals = path.join(dir, 'functions.json');
      const known = fs.existsSync(totals)
        ? (JSON.parse(fs.readFileSync(totals, 'utf8')) as Record<string, string[]>)
        : {};
      for (const [id, names] of functionsByModule(shipMap, moduleMaps)) known[id] = names;
      const tmp = `${totals}.${process.pid}`;
      fs.writeFileSync(tmp, JSON.stringify(known));
      fs.renameSync(tmp, totals);
    },
  };
}
