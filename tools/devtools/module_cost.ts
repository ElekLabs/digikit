// What one module costs, from one voice: `mise run module:cost -- MODULE [--device ID] [--emu | --run-dir DIR] [--out DIR] [--json]`
// (docs/INSTRUMENTATION.md "Module cost"). The producers are the existing tools; this file runs them and joins their numbers:
//   1. the SHARC-only rig (`rig_profile.ts`, no emulator): exact instructions per block and per sample, the hottest functions and DO loops;
//   2. the calibration step of the module (`wb profile calibrate run --emu --emu-window`, the module's `calibration.toml`) on the emulator of --run-dir: the
//      runtime's DSP rows of the module's slot, its share of the block budget (`patchkit budget`), the instruction counts per pc credited to the module
//      by dkprof (load table and address map), the tiers of the DSP, and the host cost of the DSP thread.
//   3. the report of the SHARC fast tier over the capture window (`sharc.tier_report`): which roots were built or refused and why, the
//      calls handed back to the interpreter and where the kernels exited, through the adapter of packages/sharc-rig-kit (series `emu.sharc.tier*`).
// Without --emu or --run-dir only step 1 runs. `--emu` builds the daemon with the `sharc-profile` feature (`verify_build profile-daemon`),
// starts it on a card with the debug module and the module (`dk:dev`), runs step 2 on it and stops it; `--run-dir DIR` uses the caller's
// running daemon instead (it needs that feature and the debug module on its card). The default run directory `out/native/run` is never used.
// The rig binary and patchkit come from DIGI_SHARC_RIG and DIGI_PATCHKIT, else dist/.
import { spawnSync } from 'node:child_process';
import { globSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readAddrMap } from './addrmap-file.ts';
import { DkProf, type AddrMapJson, type LoadTableJson } from '../../packages/dk-session/src/dkprof.ts';
import {
  budget,
  patchkit,
  tierReportFromDaemon,
  tierSeries,
  type Device,
  type TierReportData,
} from '../../packages/sharc-rig-kit/src/index.ts';
import { loadWorkbenchDevices } from '../../packages/workbench-core/src/node/workbench-devices.ts';
import { parseCalCase } from '../../packages/workbench-core/src/calibration/calprofile.ts';
import type { CalProfileDoc } from '../../packages/workbench-core/src/profile/calibration-view.ts';
import type { EmuWindow } from '../../packages/workbench-core/src/profile/emu-window.ts';
import {
  budgetShare,
  hostRates,
  mean,
  moduleCredit,
  moduleRows,
  perSamplePerVoice,
  tierSplit,
  type HostRates,
  type ModuleCredit,
  type PcReport,
} from '../../packages/workbench-core/src/profile/module-cost.ts';
import { buildProfile, sharcPart } from '../../packages/workbench-core/src/profile/profile-artifact.ts';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '../..');

/** Samples a rig block renders (every rig call is one 32-frame block). */
const FRAMES_PER_BLOCK = 32;
/** One voice: the calibration step holds one note and the rig case sounds one voice. */
const VOICES = 1;
const TOP = 8;

const USAGE =
  'usage: mise run module:cost -- MODULE [--device ID] [--emu | --run-dir DIR] [--profile FILE] [--out DIR] [--json]';

function arg(name: string): string | undefined {
  const i = process.argv.indexOf(name);
  return i < 0 ? undefined : process.argv[i + 1];
}

const requestedModule = process.argv[2];
// the devices are those of devices/*.toml, as in wb.mjs; the default is the first that runs the digikit runtime
const devices = loadWorkbenchDevices(path.join(repo, 'devices'));
const device = (arg('--device') ?? devices.runtimeIds[0]) as Device;
if (!requestedModule || requestedModule.startsWith('--') || !devices.runtimeIds.includes(device)) {
  console.error(`${USAGE}\ndevices: ${devices.runtimeIds.join(', ')}`);
  process.exit(2);
}
// the narrowed value, for the function declarations below (a declaration is hoisted: narrowing does not reach it)
const moduleId: string = requestedModule;
const runDir = arg('--run-dir');
const ownDaemon = process.argv.includes('--emu');
if (ownDaemon && runDir) {
  console.error(`--emu starts its own daemon, --run-dir uses yours: give one\n${USAGE}`);
  process.exit(2);
}
// --profile FILE: the emulator part runs every case of that calibration profile (a fixture's probes) instead of the module's own case
const profileFile = arg('--profile');
const asJson = process.argv.includes('--json');
const out = path.resolve(arg('--out') ?? path.join(repo, 'out/runs/module-cost', moduleId, device));
// runs are idempotent: the output folder holds this run only
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const readJson = <T>(file: string): T => JSON.parse(readFileSync(file, 'utf8')) as T;
const note = (line: string) => console.error(`module:cost: ${line}`);

function run(label: string, args: string[]): void {
  note(label);
  const r = spawnSync('node', args, { cwd: repo, encoding: 'utf8', maxBuffer: 64 << 20 });
  if (r.status !== 0)
    throw new Error(
      `${label} failed (exit ${r.status}):\n${(r.stderr || r.stdout).trim().split('\n').slice(-12).join('\n')}`,
    );
}

/** Which core library a run paired with: numbers of a plain core are not those of a profile-guided one. */
interface CoreUsed {
  kind: 'pgo' | 'plain';
  key: string;
}

/** The profiling daemon this run started: its run directory, and how to stop it. */
interface OwnDaemon {
  runDir: string;
  /** The core library the daemon runs with: `pgo` when the store gave the profile-guided one (it names a `..._PLAIN` twin), else `plain`. */
  core: CoreUsed;
  stop(): void;
}

/**
 * Builds the `sharc-profile` daemon of the device (no fallback to another daemon) and starts it with `dk:dev` on a card with the debug
 * module and the module. The daemon and its core library are given to the `dk:dev` child only (`DIGI_EMUD_<DEV>`, `DIGI_SHARC_CORE_LIB_<DEV>`).
 */
function startOwnDaemon(): OwnDaemon {
  const envFile = path.join(out, 'profile-daemon.env.json');
  note(`building the sharc-profile daemon of ${device} (verify_build profile-daemon)`);
  const built = spawnSync(
    'uv',
    ['run', 'python', '-m', 'tools.devtools.verify_build', 'profile-daemon', '--device', device, '--env-out', envFile],
    { cwd: repo, encoding: 'utf8', maxBuffer: 64 << 20 },
  );
  if (built.status !== 0)
    throw new Error(
      `cannot build the sharc-profile daemon of ${device} (exit ${built.status}); module:cost will not use a daemon without it:\n${(built.stderr || built.stdout).trim().split('\n').slice(-12).join('\n')}`,
    );
  // DIGI_EMUD_<DEV> and DIGI_SHARC_CORE_LIB_<DEV>: the daemon and the core library that matches this checkout
  const provided = readJson<Record<string, string>>(envFile);
  const key = `DIGI_EMUD_${device.toUpperCase()}`;
  const binary = provided[key];
  if (!binary) throw new Error(`verify_build profile-daemon named no ${key}`);
  const env = { ...process.env, ...provided };
  const devArgs = [
    path.join(here, 'dk-dev.mjs'), // a profile's cases press keys: the remote module is on the card
    profileFile ? `digikit/debug,digikit/remote,${moduleId}` : `digikit/debug,${moduleId}`,
    '--device',
    device,
    '--dsp',
    'sharc',
    '--why',
    'module:cost measures the SHARC cost of the module',
  ];
  note(`starting ${binary} with dk:dev (${moduleId} and the debug module on its card)`);
  const started = spawnSync('node', [...devArgs, '--json'], { cwd: repo, env, encoding: 'utf8', maxBuffer: 64 << 20 });
  if (started.status !== 0)
    throw new Error(
      `dk:dev could not start the profiling daemon (exit ${started.status}):\n${(started.stderr || started.stdout).trim().split('\n').slice(-12).join('\n')}`,
    );
  const report = JSON.parse(started.stdout.trim().split('\n').at(-1)!) as { runDir: string };
  const lib = `DIGI_SHARC_CORE_LIB_${device.toUpperCase()}`;
  if (!provided[lib]) throw new Error(`verify_build profile-daemon named no ${lib}`);
  return {
    runDir: report.runDir,
    core: { kind: `${lib}_PLAIN` in provided ? 'pgo' : 'plain', key: path.basename(path.dirname(provided[lib])) },
    stop() {
      spawnSync('node', [...devArgs, '--stop'], { cwd: repo, env, encoding: 'utf8' });
    },
  };
}

const prof = await DkProf.create(Uint8Array.from(readFileSync(path.join(repo, 'apps/web/public/dkprof.wasm'))));
const bud = budget(device);
const factors = readJson<{ dsp_block_rate: number }>(path.join(repo, 'devices/cycle-factors.json'));
const blocksPerSecond = factors.dsp_block_rate;

// ---- 1. the rig ----
const rigDir = path.join(out, 'rig');
run('SHARC-only rig', [path.join(here, 'rig_profile.ts'), moduleId, '--device', device, '--out', rigDir, '--print']);
const rigProfile = readJson<{
  run: { case_id: string };
  rig: { map: AddrMapJson; analyses?: Record<string, unknown> };
}>(path.join(rigDir, 'profile.json'));
const rigReport = prof.profileReport({
  profile: rigProfile,
  maps: [rigProfile.rig.map],
  analyses: rigProfile.rig.analyses,
  top: 1000,
}) as unknown as PcReport;
const rig = moduleCredit(rigReport, moduleId, TOP);
if (!rig.insn)
  throw new Error(`the rig profile credits no instruction to ${moduleId} (owners: see ${rigDir}/profile.json)`);

// ---- 2. the emulator ----
interface Emu {
  case: string;
  captures: number;
  rows: ReturnType<typeof moduleRows>;
  rows_per_block: number;
  credit: { per_block: number; blocks: number; functions: ModuleCredit['functions']; loops: ModuleCredit['loops'] };
  tiers: ReturnType<typeof tierSplit>;
  /** Host cost of the DSP worker thread over the first capture, per emulated audio second. */
  host: HostRates;
  /** The fast tier's report of the first capture window; the series are the profile annotations (`emu.sharc.tier*`), or why there are none. */
  tier: ReturnType<typeof tierSeries>;
  notes: string[];
}

/** The fast-tier report of the window as plain data (`tier` in the window file is the daemon's answer, absent from older files). */
const tierOf = (window: { tier?: unknown }): TierReportData | undefined =>
  tierReportFromDaemon(window.tier as Parameters<typeof tierReportFromDaemon>[0]);

let calibrated: string | undefined;
/** Runs the calibration once per run: the module's own case, or every case of --profile. */
function calibrate(dir: string, caseId?: string): string {
  if (calibrated) return calibrated;
  const cal = path.join(out, 'calibration');
  run(`calibration ${caseId ? `case ${caseId}` : `profile ${profileFile}`} on ${path.resolve(dir)}`, [
    path.join(here, 'wb.mjs'),
    '--emu',
    '--run-dir',
    path.resolve(dir),
    'profile',
    'calibrate',
    'run',
    '--profile',
    profileFile ? path.resolve(profileFile) : 'modules',
    ...(caseId ? ['--case', caseId] : []),
    '--emu-window',
    '--out',
    cal,
  ]);
  return (calibrated = cal);
}

/** The case ids of the calibration run, in run order. */
function caseIds(cal: string): string[] {
  const index = readJson<{ captures: { case: string; file?: string }[] }>(path.join(cal, 'run.json')).captures;
  return [...new Set(index.filter((c) => c.file).map((c) => c.case))];
}

function emulator(dir: string, wanted?: string): Emu {
  let caseId = wanted;
  if (!caseId) {
    const caseFile = globSync('modules/*/*/*/calibration.toml', { cwd: repo }).find(
      (f) => parseCalCase(readFileSync(path.join(repo, f), 'utf8'), f).module === moduleId,
    );
    if (!caseFile) throw new Error(`${moduleId} ships no calibration.toml with module = "${moduleId}"`);
    caseId = parseCalCase(readFileSync(path.join(repo, caseFile), 'utf8'), caseFile).id;
  }
  const cal = calibrate(dir, profileFile ? undefined : caseId);
  const index = readJson<{ captures: { case: string; file?: string }[] }>(path.join(cal, 'run.json')).captures;
  const of = (id: string) =>
    index.flatMap(({ case: name, file }) =>
      name === id && file
        ? [
            {
              profile: readJson<CalProfileDoc>(path.join(cal, file)),
              window: readJson<EmuWindow & { loads?: LoadTableJson; loads_unavailable?: string }>(
                path.join(cal, file.replace(/\.profile\.json$/, '.emu.window.json')),
              ),
            },
          ]
        : [],
    );
  const mine = of(caseId);
  if (!mine.length) throw new Error(`the run has no capture of the case ${caseId}`);

  // the module's address map: the same pack the case installed; dkprof credits a pc by this map and the load table of the window
  const map = path.join(out, 'module.addrmap.json');
  patchkit(['pack', moduleId, '-o', path.join(out, 'module.dkm'), '--device', device, '--addrmap', map]);
  const moduleMap = readAddrMap<AddrMapJson>(map);
  const notes: string[] = [];
  const credits = mine.map(({ window }) => {
    if (!window.loads) throw new Error(`no load table for the window: ${window.loads_unavailable ?? 'unknown reason'}`);
    const sharc = sharcPart(window.sharc);
    const doc = buildProfile({
      run: { id: `emu-${caseId}`, target: device, loads: window.loads },
      sharc,
      extras: tierSeries(tierOf(window)),
    });
    const report = prof.profileReport({
      profile: doc,
      maps: [moduleMap],
      loads: window.loads,
      top: 1000,
    }) as unknown as PcReport;
    return { credit: moduleCredit(report, moduleId, TOP), window, host: hostRates(sharc.metrics) };
  });
  const per_block = mean(credits.map((c) => c.credit.per_block));
  const first = credits[0];
  if (!first) throw new Error(`the run has no capture of the case ${caseId}`);
  const rows = moduleRows(
    mine.map((m) => m.profile),
    moduleId,
  );
  const rowsPerBlock = rows.reduce((a, r) => a + r.per_block, 0);
  notes.push(
    'per-pc rows do not carry their tier: the tier split is the whole DSP (stock firmware included); the module has the credited instructions only',
  );
  return {
    case: caseId,
    captures: mine.length,
    rows,
    rows_per_block: rowsPerBlock,
    credit: { per_block, blocks: first.credit.blocks, functions: first.credit.functions, loops: first.credit.loops },
    tiers: tierSplit(first.window.sharc, first.credit.insn),
    host: first.host,
    tier: tierSeries(tierOf(first.window)),
    notes,
  };
}

const own = ownDaemon ? startOwnDaemon() : undefined;
let emu: Emu | undefined;
let more: Emu[] = []; // --profile: the other cases of the profile
let core: CoreUsed | undefined; // unknown for the daemon of a --run-dir
try {
  const dir = own?.runDir ?? runDir;
  if (dir && profileFile) {
    // every case of the profile, the stock case first
    [emu, ...more] = caseIds(calibrate(dir)).map((id) => emulator(dir, id));
  } else emu = dir ? emulator(dir) : undefined;
  core = own?.core;
} finally {
  own?.stop();
}

const cost = {
  schema: 'dk.modulecost/1',
  module: moduleId,
  device,
  voices: VOICES,
  frames_per_block: FRAMES_PER_BLOCK,
  blocks_per_second: blocksPerSecond,
  rig: {
    case: rigProfile.run.case_id,
    blocks: rig.blocks,
    insn_per_block: rig.per_block,
    insn_per_sample_per_voice: perSamplePerVoice(rig.per_block, FRAMES_PER_BLOCK, VOICES),
    insn_per_audio_s: rig.per_block * blocksPerSecond,
    runtime_adapter_insn_per_block: rig.others_per_block,
    budget: budgetShare(rig.per_block, { voice_block: bud.voiceBlock, headroom: bud.headroom }),
    functions: rig.functions,
    loops: rig.loops,
  },
  ...(emu
    ? {
        emulator: {
          ...emu,
          core: core ?? null,
          ...(more.length ? { cases: [emu, ...more] } : {}),
          budget: budgetShare(emu.rows_per_block, { voice_block: bud.voiceBlock, headroom: bud.headroom }),
        },
      }
    : {}),
};
writeFileSync(path.join(out, 'module-cost.json'), `${JSON.stringify(cost, null, 2)}\n`);

// ---- print ----
const f = (n: number, d = 1) => n.toLocaleString('en-US', { minimumFractionDigits: d, maximumFractionDigits: d });
const pct = (n: number | null) => (n === null ? 'n/a' : `${f(n)} %`);
type Row = { addr: number; fields: Record<string, unknown> };

/** The fast-tier series of the window as lines: the roots by state, the refused ones with their reasons, the busiest roots with their declines and exits. */
function tierLines(t: ReturnType<typeof tierSeries>): string[] {
  const l: string[] = [];
  if (t.metrics.length) {
    for (const m of t.metrics) l.push(`  fast tier: not available (${m.na_reason})`);
    return l;
  }
  const rows = (series: string): Row[] => t.annotations.filter((a) => a.series === series);
  const roots = rows('emu.sharc.tier');
  const declines = rows('emu.sharc.tier.decline');
  const exits = rows('emu.sharc.tier.exit');
  const hex = (n: number) => `0x${n.toString(16).padStart(6, '0')}`;
  const count = (s: string) => roots.filter((r) => r.fields.tier === s).length;
  l.push(
    `  fast tier of the whole DSP: ${roots.length} roots, ${count('built')} built, ${count('refused')} refused, ${count('untried')} untried (declines and exits count this window; calls and insns since start)`,
  );
  // the refusals by reason, the commonest first, each with a few roots to look at
  const byReason = new Map<string, number[]>();
  for (const r of roots.filter((x) => x.fields.tier === 'refused'))
    byReason.set(String(r.fields.reason), [...(byReason.get(String(r.fields.reason)) ?? []), r.addr]);
  for (const [reason, pcs] of [...byReason].toSorted((a, b) => b[1].length - a[1].length).slice(0, TOP))
    l.push(
      `    ${pcs.length} refused: ${reason} (${pcs.slice(0, 3).map(hex).join(', ')}${pcs.length > 3 ? ', ...' : ''})`,
    );
  const busy = roots
    .filter((r) => r.fields.tier === 'built' && Number(r.fields.calls) > 0)
    .toSorted((a, b) => Number(b.fields.insns) - Number(a.fields.insns))
    .slice(0, TOP);
  for (const r of busy) {
    const declined = Object.entries(r.fields)
      .filter(([k]) => k.startsWith('declined_'))
      .map(([k, v]) => `${k.slice('declined_'.length)} ${v}`);
    l.push(
      `    root ${hex(r.addr)} built: ${f(Number(r.fields.calls), 0)} calls, ${f(Number(r.fields.insns), 0)} insns` +
        (declined.length ? `, handed back: ${declined.join(', ')}` : ''),
    );
    for (const d of declines.filter((x) => x.addr === r.addr))
      l.push(`      declined (${f(Number(d.fields.count), 0)}x): ${d.fields.reason}`);
    const mine = exits
      .filter((x) => x.fields.root === r.addr)
      .toSorted((a, b) => Number(b.fields.count) - Number(a.fields.count))
      .slice(0, 3);
    for (const x of mine)
      l.push(
        `      exit at ${hex(x.addr)} ${x.fields.kind}: ${f(Number(x.fields.count), 0)}x, ${f(Number(x.fields.insns), 0)} insns before it`,
      );
  }
  return l;
}

function emuLines(e: Emu, coreUsed: CoreUsed | null): string[] {
  const l: string[] = [];
  const share = budgetShare(e.rows_per_block, { voice_block: bud.voiceBlock, headroom: bud.headroom });
  l.push('', `Emulator, calibration case ${e.case}, ${e.captures} captures`);
  l.push(
    coreUsed
      ? `  SHARC core library: ${coreUsed.kind === 'pgo' ? 'PGO' : 'plain (no fresh PGO profile)'}, key ${coreUsed.key}`
      : '  SHARC core library: unknown (the daemon of --run-dir)',
  );
  for (const x of e.rows)
    l.push(
      `  DSP row ${x.row} (${x.kind}): ${f(x.per_block)} instructions per block, ${f(x.calls, 0)} calls, max ${f(x.max_call, 0)} per call, ${f(x.max_block, 0)} per block`,
    );
  l.push(
    `  budget: ${pct(share.pct_of_voice_block)} of one voice's ${f(share.voice_block, 0)}, ${pct(share.pct_of_headroom)} of the headroom ${f(share.headroom, 0)}`,
  );
  l.push(
    `  credited by address (load table and map): ${f(e.credit.per_block)} per block over ${e.credit.blocks} blocks`,
  );
  const t = e.tiers;
  l.push(
    `  tiers of the whole DSP over the window: fast ${f(t.counted.fast, 0)}, block ${f(t.counted.block, 0)}, interpreted ${f(t.counted.interpreted, 0)}` +
      (t.engine_tiers
        ? `; engine since start: fast ${f(t.engine_tiers.fast, 0)}, block ${f(t.engine_tiers.block, 0)}, interpreted ${f(t.engine_tiers.interpreted, 0)}, traps ${t.engine_tiers.traps}`
        : ''),
  );
  l.push(
    `  the module is ${f(t.module_share_of_counted, 2)} % of the counted instructions; its own tier split is not available`,
  );
  l.push(...tierLines(e.tier));
  const h = e.host;
  const rate = (v: number | null, unit: string) => (v === null ? 'N/A' : `${f(v, 0)} ${unit}`);
  l.push(
    `  host.dsp per audio second (${f(h.audio_s, 2)} s): cpu ${rate(h.cpu_ns_per_audio_s, 'ns')}, cycles ${rate(h.cycles_per_audio_s, 'cycles')}, insns ${rate(h.insns_per_audio_s, 'insn')}`,
  );
  for (const n of e.notes) l.push(`  note: ${n}`);
  return l;
}

function lines(): string[] {
  const l: string[] = [];
  const r = cost.rig;
  l.push(`${moduleId} on ${device}, one voice (${out})`);
  l.push('');
  l.push(`SHARC rig, case ${r.case}, ${r.blocks} blocks`);
  l.push(
    `  ${f(r.insn_per_block)} instructions per block, ${f(r.insn_per_sample_per_voice, 2)} per sample per voice, ${f(r.insn_per_audio_s, 0)} per audio second`,
  );
  l.push(
    `  runtime adapter around it: ${f(r.runtime_adapter_insn_per_block)} per block, the block hook included (not the module's)`,
  );
  l.push(
    `  budget: ${pct(r.budget.pct_of_voice_block)} of one voice's ${f(r.budget.voice_block, 0)}, ${pct(r.budget.pct_of_headroom)} of the headroom ${f(r.budget.headroom, 0)}`,
  );
  l.push('  hottest functions:');
  for (const x of r.functions)
    l.push(`    ${f(x.per_block).padStart(9)}/block  ${f(x.share).padStart(5)} %  ${x.name}`);
  l.push('  hottest DO loops (own instructions):');
  for (const x of r.loops) l.push(`    ${f(x.per_block).padStart(9)}/block  ${f(x.share).padStart(5)} %  ${x.name}`);
  const e = cost.emulator;
  if (!e) {
    l.push('', 'Emulator: not run (--emu starts a profiling daemon; --run-dir DIR uses the daemon of DIR)');
    return l;
  }
  for (const x of e.cases ?? [e]) l.push(...emuLines(x, e.core));
  return l;
}
console.log(asJson ? JSON.stringify(cost, null, 2) : lines().join('\n'));
