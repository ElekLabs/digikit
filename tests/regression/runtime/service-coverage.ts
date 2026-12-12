import fs from 'node:fs';
import path from 'node:path';
import type { Device, Session } from '@digi/test-support';
import { readLoadTable, resolveAddresses } from './addrmap.ts';
import { shipMapOf, type RuntimePlan } from './runtime-plan.ts';
import { serviceMapPath } from './service-files.ts';

/**
 * Which functions of one loaded service the guest ran, per test (opt-in: `DIGI_COVERAGE_DIR`, spike). The daemon records the ColdFire
 * instructions that run inside the service's load range (`coverage.start`, packages/emulator/coldfire/src/coverage.rs); this maps the dumped
 * addresses to functions through the service's own address map (`patchkit addr`, docs/ADDRMAP.md).
 *
 * A reload starts a new runtime and with it a new recording: call `start` after each boot. The recording then holds what the test body ran after
 * that point; the service's start-up and the boot checks are not in it.
 */
export interface ServiceCoverage {
  /** Record from now on in this runtime (drops earlier hits). */
  start(session: Session, plan: RuntimePlan): Promise<void>;
  /** The functions hit since the last `start`, recorded under `test`; rewrites the report files. */
  collect(session: Session, test: string): Promise<void>;
}

interface MapEntry {
  cpu: string;
  addr: number;
  size: number;
  name: string;
}

/** A symbol of the map that is code: the statics of the service are upper case (`DKRT_FXP`), its functions are not. */
const isFunction = (e: MapEntry) => e.cpu === 'cf' && e.size > 0 && !e.name.startsWith('.') && !/^[A-Z0-9_]+$/.test(e.name);

export function serviceCoverage(device: Device, service: string, moduleId: string, dir = process.env.DIGI_COVERAGE_DIR): ServiceCoverage | undefined {
  if (!dir) return undefined;
  const mapFile = serviceMapPath(device, service);
  const entries = (JSON.parse(fs.readFileSync(mapFile, 'utf8')) as { entries: MapEntry[] }).entries;
  const functions = [...new Set(entries.filter(isFunction).map((e) => e.name))];
  const known = new Set(functions);
  const own = (name: string) => name.includes(`dkrt_svc_${service}::`);
  let load: { base: number; size: number } | undefined;
  const tests: { test: string; instructions: number; hit: string[] }[] = [];

  const write = () => {
    const hitEver = new Set(tests.flatMap((t) => t.hit));
    const report = {
      device,
      service,
      note: 'functions of the service run after each boot of the test; "own" are the functions of the service crate',
      functions: functions.length,
      ownFunctions: functions.filter(own).length,
      tests: tests.map((t) => ({ test: t.test, instructions: t.instructions, hit: t.hit, hitOwn: t.hit.filter(own) })),
      neverHit: functions.filter((f) => !hitEver.has(f)),
      neverHitOwn: functions.filter((f) => own(f) && !hitEver.has(f)),
    };
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, `coverage-${device}-${service}.json`), JSON.stringify(report, null, 1));
    const short = (n: string) => (n.length > 90 ? `${n.slice(0, 87)}...` : n);
    const md = [
      `# ${service} coverage on ${device}`,
      '',
      `${report.ownFunctions} functions in the service crate, ${functions.length} in the file; ${hitEver.size} hit by the tests below.`,
      '',
      '| test | instructions | functions hit | own |',
      '| --- | ---: | ---: | ---: |',
      ...report.tests.map((t) => `| ${t.test} | ${t.instructions} | ${t.hit.length} | ${t.hitOwn.length} |`),
      '',
      `## Own functions never hit (${report.neverHitOwn.length})`,
      '',
      ...report.neverHitOwn.map((f) => `- \`${short(f)}\``),
      '',
    ].join('\n');
    fs.writeFileSync(path.join(dir, `coverage-${device}-${service}.md`), md);
  };

  return {
    async start(session, plan) {
      const shipMap = shipMapOf(plan);
      if (!shipMap) throw new Error('coverage: no address map for the image of this plan');
      const hit = (await readLoadTable(session, plan, shipMap)).find((l) => l.id === moduleId);
      if (!hit) throw new Error(`coverage: ${moduleId} is not in the load table`);
      load = { base: hit.base, size: hit.size };
      await session.client.coverageStart([[hit.base, hit.base + hit.size]]);
    },
    async collect(session, test) {
      if (!load) return;
      const { hits } = await session.client.coverageDump();
      const resolved = hits.length ? await resolveAddresses([mapFile], [{ id: moduleId, base: load.base }], hits) : [];
      tests.push({ test, instructions: hits.length, hit: [...new Set(resolved.flatMap((r) => (r.name && known.has(r.name) ? [r.name] : [])))] });
      write();
    },
  };
}
