// What one module costs, from one voice: `mise run module:cost -- MODULE [--device dt2|dn2] [--run-dir DIR] [--out DIR] [--json]`
// (docs/INSTRUMENTATION.md "Module cost"). The producers are the existing tools; this file runs them and joins their numbers:
//   1. the SHARC-only rig (`rig_profile.ts`, no emulator): exact instructions per block and per sample, the hottest functions and DO loops;
//   2. the calibration step of the module (`wb profile calibrate run --emu --emu-window`, the module's `calibration.toml`) on the emulator of --run-dir: the
//      runtime's DSP rows of the module's slot, its share of the block budget (`patchkit budget`), the instruction counts per pc credited to the module
//      by dkprof (load table and address map), the tiers of the DSP, and the host time of the DSP worker thread with and without the module's voice.
// Without --run-dir only step 1 runs (the emulator is the caller's: nothing here starts one or touches the default run directory).
// The rig binary and patchkit come from DIGI_SHARC_RIG and DIGI_PATCHKIT, else dist/; the daemon needs the `sharc-profile` feature.
import { spawnSync } from 'node:child_process';
import { globSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { DkProf } from '../../packages/dk-session/src/dkprof.ts';
import { budget, patchkit, type Device } from '../../packages/sharc-rig-kit/src/index.ts';
import { parseCalCase } from '../../packages/workbench-core/src/calibration/calprofile.ts';
import type { CalProfileDoc } from '../../packages/workbench-core/src/profile/calibration-view.ts';
import type { EmuWindow } from '../../packages/workbench-core/src/profile/emu-window.ts';
import {
  budgetShare,
  hostCost,
  mean,
  moduleCredit,
  moduleRows,
  perSamplePerVoice,
  tierSplit,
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

const USAGE = 'usage: mise run module:cost -- MODULE [--device dt2|dn2] [--run-dir DIR] [--out DIR] [--json]';

function arg(name: string): string | undefined {
  const i = process.argv.indexOf(name);
  return i < 0 ? undefined : process.argv[i + 1];
}

const moduleId = process.argv[2];
const device = (arg('--device') ?? 'dt2') as Device;
if (!moduleId || moduleId.startsWith('--') || (device !== 'dt2' && device !== 'dn2')) {
  console.error(USAGE);
  process.exit(2);
}
const runDir = arg('--run-dir');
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

const prof = await DkProf.create(Uint8Array.from(readFileSync(path.join(repo, 'apps/web/public/dkprof.wasm'))));
const bud = budget(device);
const factors = readJson<{ dsp_block_rate: number }>(path.join(repo, 'devices/cycle-factors.json'));
const blocksPerSecond = factors.dsp_block_rate;

// ---- 1. the rig ----
const rigDir = path.join(out, 'rig');
run('SHARC-only rig', [path.join(here, 'rig_profile.ts'), moduleId, '--device', device, '--out', rigDir, '--print']);
const rigProfile = readJson<{ run: { case_id: string }; rig: { map: object; analyses?: Record<string, unknown> } }>(
  path.join(rigDir, 'profile.json'),
);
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
  host: ReturnType<typeof hostCost> & { denominator: 'emulator credit' | 'rig' };
  notes: string[];
}

function emulator(dir: string): Emu {
  const caseFile = globSync('modules/*/*/*/calibration.toml', { cwd: repo }).find(
    (f) => parseCalCase(readFileSync(path.join(repo, f), 'utf8'), f).module === moduleId,
  );
  if (!caseFile) throw new Error(`${moduleId} ships no calibration.toml with module = "${moduleId}"`);
  const caseId = parseCalCase(readFileSync(path.join(repo, caseFile), 'utf8'), caseFile).id;
  const cal = path.join(out, 'calibration');
  run(`calibration cases stock and ${caseId} on ${path.resolve(dir)}`, [
    path.join(here, 'wb.mjs'),
    '--emu',
    '--run-dir',
    path.resolve(dir),
    'profile',
    'calibrate',
    'run',
    '--profile',
    'modules',
    '--case',
    'stock',
    '--case',
    caseId,
    '--emu-window',
    '--out',
    cal,
  ]);
  const index = readJson<{ captures: { case: string; file?: string }[] }>(path.join(cal, 'run.json')).captures;
  const of = (id: string) =>
    index
      .filter((c) => c.case === id && c.file)
      .map((c) => ({
        profile: readJson<CalProfileDoc>(path.join(cal, c.file!)),
        window: readJson<EmuWindow & { loads?: { modules: unknown[] }; loads_unavailable?: string }>(
          path.join(cal, c.file!.replace(/\.profile\.json$/, '.emu.window.json')),
        ),
      }));
  const stock = of('stock');
  const mine = of(caseId);
  if (!mine.length || !stock.length)
    throw new Error(`the run has captures of ${mine.length} module case and ${stock.length} stock case`);

  // the module's address map: the same pack the case installed; dkprof credits a pc by this map and the load table of the window
  const map = path.join(out, 'module.addrmap.json');
  patchkit(['pack', moduleId, '-o', path.join(out, 'module.dkm'), '--device', device, '--addrmap', map]);
  const moduleMap = readJson<object>(map);
  const notes: string[] = [];
  const credits = mine.map(({ window }) => {
    if (!window.loads) throw new Error(`no load table for the window: ${window.loads_unavailable ?? 'unknown reason'}`);
    const doc = buildProfile({
      run: { id: `emu-${caseId}`, target: device, loads: window.loads },
      sharc: sharcPart(window.sharc),
    });
    const report = prof.profileReport({
      profile: doc,
      maps: [moduleMap],
      loads: window.loads,
      top: 1000,
    }) as unknown as PcReport;
    return { credit: moduleCredit(report, moduleId, TOP), window };
  });
  const per_block = mean(credits.map((c) => c.credit.per_block));
  const first = credits[0]!;
  const rows = moduleRows(
    mine.map((m) => m.profile),
    moduleId,
  );
  const rowsPerBlock = rows.reduce((a, r) => a + r.per_block, 0);
  const denominator = per_block > 0 ? 'emulator credit' : 'rig';
  notes.push(
    'per-pc rows do not carry their tier: the tier split is the whole DSP (stock firmware included); the module has the credited instructions only',
  );
  notes.push(
    `the baseline is the stock case (a stock machine voice on track 1, nothing loaded): the host delta is the module's voice minus that voice, over ${stock.length} and ${mine.length} windows`,
  );
  notes.push(
    'the daemon reports host DSP-thread time (status audio.dsp_tiers), not host instructions (dsp_thread_insns_per_audio_s is coupled-run only)',
  );
  notes.push(
    'sharc.profile (region profile) is on in every window of both cases: host time includes its overhead and is no device figure',
  );
  return {
    case: caseId,
    captures: mine.length,
    rows,
    rows_per_block: rowsPerBlock,
    credit: { per_block, blocks: first.credit.blocks, functions: first.credit.functions, loops: first.credit.loops },
    tiers: tierSplit(first.window.sharc, first.credit.insn),
    host: {
      ...hostCost(
        stock.map((s) => s.window.host),
        mine.map((m) => m.window.host),
        per_block > 0 ? per_block : rig.per_block,
        blocksPerSecond,
      ),
      denominator,
    },
    notes,
  };
}

const emu = runDir ? emulator(runDir) : undefined;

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
          budget: budgetShare(emu.rows_per_block, { voice_block: bud.voiceBlock, headroom: bud.headroom }),
        },
      }
    : {}),
};
writeFileSync(path.join(out, 'module-cost.json'), `${JSON.stringify(cost, null, 2)}\n`);

// ---- print ----
const f = (n: number, d = 1) => n.toLocaleString('en-US', { minimumFractionDigits: d, maximumFractionDigits: d });
const pct = (n: number | null) => (n === null ? 'n/a' : `${f(n)} %`);
function lines(): string[] {
  const l: string[] = [];
  const r = cost.rig;
  l.push(`${moduleId} on ${device}, one voice (${out})`);
  l.push('');
  l.push(`SHARC rig, case ${r.case}, ${r.blocks} blocks`);
  l.push(
    `  ${f(r.insn_per_block)} instructions per block, ${f(r.insn_per_sample_per_voice, 2)} per sample per voice, ${f(r.insn_per_audio_s, 0)} per audio second`,
  );
  l.push(`  runtime adapter around it: ${f(r.runtime_adapter_insn_per_block)} per block (not the module's)`);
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
    l.push('', 'Emulator: not run (--run-dir DIR runs the calibration case on the emulator of DIR)');
    return l;
  }
  l.push('', `Emulator, calibration case ${e.case}, ${e.captures} captures`);
  for (const x of e.rows)
    l.push(
      `  DSP row ${x.row} (${x.kind}): ${f(x.per_block)} instructions per block, ${f(x.calls, 0)} calls, max ${f(x.max_call, 0)} per call, ${f(x.max_block, 0)} per block`,
    );
  l.push(
    `  budget: ${pct(e.budget.pct_of_voice_block)} of one voice's ${f(e.budget.voice_block, 0)}, ${pct(e.budget.pct_of_headroom)} of the headroom ${f(e.budget.headroom, 0)}`,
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
  const h = e.host;
  l.push(
    `  host DSP thread: ${f(h.with_module.cpu_per_audio_s, 3)} s per audio second with the voice (${h.with_module.windows} windows, ${f(h.with_module.min_cpu_per_audio_s, 3)} to ${f(h.with_module.max_cpu_per_audio_s, 3)}), ${f(h.baseline.cpu_per_audio_s, 3)} baseline (${h.baseline.windows} windows, ${f(h.baseline.min_cpu_per_audio_s, 3)} to ${f(h.baseline.max_cpu_per_audio_s, 3)})`,
  );
  l.push(
    `  difference ${f(h.delta_cpu_per_audio_s, 4)} s per audio second (window spread ${f(h.noise_cpu_per_audio_s, 4)}); module ${f(h.module_insn_per_audio_s, 0)} SHARC instructions per audio second (${h.denominator}): ${h.host_ns_per_module_insn === null ? 'n/a' : f(h.host_ns_per_module_insn, 1)} host ns per SHARC instruction`,
  );
  for (const n of e.notes) l.push(`  note: ${n}`);
  return l;
}
console.log(asJson ? JSON.stringify(cost, null, 2) : lines().join('\n'));
