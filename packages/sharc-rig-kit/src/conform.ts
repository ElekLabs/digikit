/**
 * Runs the conformance cases of one machine or effect module and returns the report (the port of the retired Python workers, docs/plans/ledgers/t1g-retirement.md). The cases come from cases.ts and run on a fresh rig each; the rules of every block are in checks.ts.
 * A case stops at its first failure.
 */
import {
  describeFx,
  describeMachine,
  fxBlockFailure,
  fxBudgetFailure,
  machineBlockFailure,
  machineBudgetFailure,
  signalBlock,
} from './checks.ts';
import {
  BLOCKS_BEFORE,
  START_SEED,
  fxCases,
  fxWordsAt,
  machineCases,
  wordsAt,
  type Case,
  type FxCase,
} from './cases.ts';
import { laterStarts, firstDifference, type FxPlay } from './any-start.ts';
import { P0, FxRig, type FxBlock, type FxRigOptions } from './fx.ts';
import { MACHINE_BASELINE } from './machine-baseline.ts';
import { MachineRig, type MachineBlock, type MachineRigOptions } from './machine.ts';
import type { RigOpener } from './ops.ts';
import { buildFx, buildMachine } from './place.ts';
import { PyRandom } from './prng.ts';
import { RUNNER, round2, type CaseResult, type FxReport, type MachineReport } from './report.ts';
import { noise, publish, writePlanes } from './samplepool.ts';
import {
  FX_ADAPTER_MAX,
  budget,
  fxBudget,
  fxLabel,
  fxWord,
  machineLabel,
  type Budget,
  type FxSpec,
  type MachineSpec,
} from './spec.ts';
import { nw } from './context.ts';

export interface ConformOptions {
  /** run only these case groups (all when empty) */
  groups?: string[];
  seed?: number;
  open?: RigOpener;
}

const SEED = 0xd1617;
const seconds = (t0: number): number => round2((performance.now() - t0) / 1000);

/** The "sample-pool" setup: the PCM planes of the case's sample (a fixed seed) and its record at pool index 0. The case's words select index 0. */
export function publishSample(rig: MachineRig, sp: MachineSpec, c: Case) {
  const [frames, rate, channels] = c.sample!;
  const left = noise(1, frames);
  const right = channels === 1 ? left : noise(2, frames);
  const poke = (a: number, w: number) => rig.poke(a, w);
  writePlanes(poke, left, right);
  publish(poke, nw(rig.built.data[sp.sampleRecords!]!), 0, frames, rate, channels);
  return { left, right };
}

/** `RigTest`: a rig's transport and built code, made up by a host test. */
export type RigTest = Pick<MachineRigOptions, 'open' | 'built'>;

export function machineBudget(sp: MachineSpec, image: ReturnType<typeof buildMachine>): Budget {
  // A machine that declares fewer voices can use a larger share of the device headroom.
  const all = budget(sp.device);
  const voices = image.desc[3] ?? 0;
  return voices >= 1 && voices < 16 ? { ...all, voiceBlock: Math.floor(all.headroom / voices) } : all;
}

type MachineCaseOptions = RigTest & {
  onBlock?: (block: MachineBlock, index: number) => void;
  onSample?: (sample: ReturnType<typeof publishSample>) => void;
};

export async function runMachineCase(
  sp: MachineSpec,
  c: Case,
  bud: Budget,
  seed: number,
  { onBlock, onSample, ...test }: MachineCaseOptions = {},
): Promise<CaseResult> {
  const t0 = performance.now();
  const first = await playMachine(sp, c, bud, { seed, ...test }, { onBlock, onSample });
  let { failure, worstSteady, worstNoteon } = first;
  if (c.anyStart && failure === null) {
    const over = await playMachine(sp, c, bud, { seed, fillSeed: START_SEED, ...test });
    worstSteady = Math.max(worstSteady, over.worstSteady);
    worstNoteon = Math.max(worstNoteon, over.worstNoteon);
    failure = over.failure ? `over other words in .PKBSS: ${over.failure}` : null;
    const d = over.failure ? null : firstDifference(first.outputs, over.outputs);
    if (d)
      failure =
        `case ${c.group}/${c.name}: the output depends on what .PKBSS held: block ${d.block} sample ${d.sample} is ` +
        `${d.first} on the first play and ${d.later} over other words; the device does not clear that memory (keep ` +
        'what must start at zero in the voice state)';
  }
  return {
    group: c.group,
    name: c.name,
    blocks: first.blocks,
    steady: worstSteady,
    noteon: worstNoteon,
    failure: failure ? `${machineLabel(sp)} ${failure}` : null,
    seconds: seconds(t0),
  };
}

/** One play of a machine case on a new rig. */
async function playMachine(
  sp: MachineSpec,
  c: Case,
  bud: Budget,
  options: MachineRigOptions,
  { onBlock, onSample }: Pick<MachineCaseOptions, 'onBlock' | 'onSample'> = {},
) {
  const rig = await MachineRig.open(sp, { recordStores: true, ...options });
  try {
    if (c.setup === 'sample-pool') {
      const sample = publishSample(rig, sp, c);
      onSample?.(sample);
    }
    rig.setNote(c.note, c.vel);
    let worstSteady = 0;
    let worstNoteon = 0;
    const trig = new Set(c.trig);
    const noteonBlocks = new Set(trig);
    if (sp.device === 'dn2') for (const k of trig) noteonBlocks.add(k + 1);
    let failure: string | null = null;
    const outputs: number[][] = [];
    let k = 0;
    for (; k < c.blocks; k++) {
      const words = wordsAt(c, k);
      rig.setParams(words);
      if (trig.has(k)) rig.trigger();
      const b = await rig.block();
      const where = describeMachine(c.group, c.name, k, words, c.note, c.vel);
      failure = machineBlockFailure(where, b, rig.stepLimit, rig.lastCtx);
      if (failure === null) {
        const noteOn = noteonBlocks.has(k);
        if (noteOn) worstNoteon = Math.max(worstNoteon, b.instructions);
        else worstSteady = Math.max(worstSteady, b.instructions);
        failure = machineBudgetFailure(where, b.instructions, noteOn, bud);
      }
      if (failure) break;
      outputs.push([...b.samples, ...b.right]);
      onBlock?.(b, k);
    }
    return { outputs, worstSteady, worstNoteon, failure, blocks: Math.min(k, c.blocks - 1) + 1 };
  } finally {
    await rig.close();
  }
}

const poly = MACHINE_BASELINE.poly;
export const POLY_BLOCKS = poly.blocks;
export const POLY_NOTES = poly.notes;

/**
 * Two voices on one core, notes `notes` (voice 1 starts four blocks late), all parameters at their defaults, then at their maxima from
 * block 6, then at their minima from block 9. A store of one voice into the other's state, or past either, fails.
 */
export async function runPoly(
  sp: MachineSpec,
  notes: [number, number],
  seed: number,
  test: RigTest = {},
): Promise<CaseResult> {
  const t0 = performance.now();
  const rig = await MachineRig.open(sp, { seed, recordStores: true, ...test });
  try {
    rig.select(0);
    rig.select(1);
    let failure: string | null = null;
    let k = 0;
    for (; k < POLY_BLOCKS && !failure; k++)
      for (const t of [0, 1]) {
        const level = k >= poly.min_block ? 'lo' : k >= poly.max_block ? 'hi' : null;
        rig.use(t);
        if (level) rig.setParams(sp.params.map((p) => [p.id, level === 'hi' ? p.hi : p.lo] as const));
        if (k === poly.second_voice_block * t) {
          rig.setNote(notes[t]!, 100);
          rig.trigger();
        }
        if (k < poly.second_voice_block * t) continue; // voice 1 has not started
        const b = await rig.block();
        if (!b.returned || b.foreign.length) {
          const why = b.foreign.join('; ') || 'the call did not return';
          failure = `${machineLabel(sp)} case writes/two-voices/notes${notes[0]},${notes[1]} block ${k} voice ${t}: the module wrote memory it does not own (${why})`;
          break;
        }
      }
    return {
      group: 'writes',
      name: `two-voices/notes${notes[0]},${notes[1]}`,
      blocks: k,
      steady: 0,
      noteon: 0,
      failure,
      seconds: seconds(t0),
    };
  } finally {
    await rig.close();
  }
}

const unique = (groups: string[]): string[] => [...new Set(groups)];

/** The groups a machine module's run produces: the ones its generated cases name, then the write-set runs. The suite asserts exactly these. */
export const machineGroups = (sp: MachineSpec): string[] => unique([...machineCases(sp).map((c) => c.group), 'writes']);

/** The groups an effect's run produces (the same for every parameter count). */
export const fxGroups = (): string[] => unique(fxCases(1).map((c) => c.group));

/** The groups of `expected` that have no case in `cases`: a generated group that left no result. */
export const groupsWithoutResult = (expected: readonly string[], cases: readonly { group: string }[]): string[] => {
  const seen = new Set(cases.map((c) => c.group));
  return expected.filter((g) => !seen.has(g));
};

/** The cases of one machine module on one device. */
export async function conformMachine(sp: MachineSpec, o: ConformOptions = {}): Promise<MachineReport> {
  const seed = o.seed ?? SEED;
  const t0 = performance.now();
  const image = buildMachine(sp); // assembles and links once; the cases reuse it
  const bud = machineBudget(sp, image);
  const built = (performance.now() - t0) / 1000;
  const groups = o.groups ?? [];
  const cases: CaseResult[] = [];
  for (const c of machineCases(sp))
    if (!groups.length || groups.includes(c.group))
      cases.push(await runMachineCase(sp, c, bud, seed, { open: o.open }));
  if (!groups.length || groups.includes('writes'))
    for (const notes of POLY_NOTES) cases.push(await runPoly(sp, notes, seed, { open: o.open }));
  return {
    label: machineLabel(sp),
    runner: RUNNER,
    build_seconds: Math.round(built * 10) / 10,
    budget: { voice_block: bud.voiceBlock, note_on_block: bud.noteOnBlock, headroom: bud.headroom },
    params: sp.params.map((p) => p.id),
    cases,
  };
}

type FxCaseOptions = Pick<FxRigOptions, 'open' | 'built' | 'profile'> & {
  onBlock?: (block: FxBlock, index: number, input: readonly number[]) => void;
};

export async function runFxCase(
  sp: FxSpec,
  c: FxCase,
  effectBudget: number,
  desc: number[],
  seed: number,
  { onBlock, ...options }: FxCaseOptions = {},
): Promise<CaseResult> {
  const t0 = performance.now();
  const open = () =>
    FxRig.open([{ pc: sp.process, state: sp.state, desc: sp.desc }], {
      sources: sp.sources,
      seed,
      recordStores: true,
      ...(c.anyStart ? { blocksBefore: BLOCKS_BEFORE } : {}),
      ...options,
    });
  const stack = desc[5]!;
  const label = `case ${c.group}/${c.name}`;
  /** The rule that a block broke, the budget apart. `faults` is the row's fault count before the block. */
  const broken = (rig: FxRig, b: FxBlock, where: string, faults: number): string | null =>
    fxBlockFailure(where, b, rig.stepLimit, faults, () => rig.foreignStores(stack, b.stores));
  const play = async (rig: FxRig, watch?: typeof onBlock): Promise<FxPlay> => {
    const rng = new PyRandom(seed);
    const masters: number[][] = [];
    let worst = 0;
    let failure: string | null = null;
    let on = true;
    let faults = 0; // the row's fault count before the block (a fresh table holds 0)
    let k = 0;
    for (; k < c.blocks; k++) {
      const raw = fxWordsAt(c, k);
      const words = raw.map((w, j) => fxWord(sp, j, w));
      words.forEach((w, j) => rig.setRowWord(0, P0 + j, w));
      if (c.toggle && k && k % c.toggle === 0) {
        on = !on;
        rig.setEnabled(0, on);
      }
      const input = signalBlock(c.signal, k, rng);
      const b = await rig.block(input);
      const where = describeFx(c.group, c.name, k, c.signal, words);
      failure = broken(rig, b, where, faults);
      faults = b.faults[0]!;
      if (failure === null) {
        worst = Math.max(worst, b.instructions);
        failure = fxBudgetFailure(where, b.instructions, effectBudget);
      }
      if (failure) break;
      masters.push(b.master);
      watch?.(b, k, input);
    }
    return { masters, worst, failure, blocks: Math.min(k, c.blocks - 1) + 1 };
  };
  const offAndOn = async (rig: FxRig): Promise<string | null> => {
    const b = await rig.switchOffAndOn(0, signalBlock(c.signal, c.blocks, new PyRandom(seed)));
    const where = `${label} at the block that switches off`;
    return broken(rig, b, where, 0) ?? fxBudgetFailure(where, b.instructions, effectBudget);
  };
  const rig = await open();
  try {
    const first = await play(rig, onBlock);
    let { failure, worst } = first;
    if (c.anyStart && failure === null)
      ({ failure, worst } = await laterStarts(label, rig, first, { play, offAndOn, open }));
    return {
      group: c.group,
      name: c.name,
      blocks: first.blocks,
      steady: worst,
      noteon: 0,
      failure: failure ? `${fxLabel(sp)} ${failure}` : null,
      seconds: seconds(t0),
    };
  } finally {
    await rig.close();
  }
}

/** The problems of an effect's description (`dk_fx_desc` words): magic, contract, parameter count, state size. */
export function descriptionProblems(desc: readonly number[]): string[] {
  const problems: string[] = [];
  if (desc[0] !== 0x444b4658) problems.push('the description has no DK_FX_MAGIC');
  if (desc[1] !== 1) problems.push(`contract ${desc[1]} is not DK_FX_V1`);
  if (desc[2]! > 8) problems.push(`${desc[2]} parameters, at most 8`);
  if (desc[3]! % 4) problems.push(`state_bytes ${desc[3]} is not a multiple of 4`);
  return problems;
}

/** The cases of one effect module. */
export async function conformFx(sp: FxSpec, o: ConformOptions = {}): Promise<FxReport> {
  const t0 = performance.now();
  const built = buildFx(sp.sources);
  const desc = fxDescription(built, sp.desc);
  const buildSeconds = (performance.now() - t0) / 1000;
  const problems = descriptionProblems(desc);
  const effectBudget = fxBudget();
  const seed = o.seed ?? SEED;
  const groups = o.groups ?? [];
  const cases: CaseResult[] = [];
  if (problems.length)
    cases.push({
      group: 'signals',
      name: 'description',
      blocks: 0,
      steady: 0,
      noteon: 0,
      failure: `${fxLabel(sp)} ${problems.join('; ')}`,
      seconds: 0,
    });
  else
    for (const c of fxCases(desc[2]!))
      if (!groups.length || groups.includes(c.group))
        cases.push(await runFxCase(sp, c, effectBudget, desc, seed, { open: o.open }));
  return {
    label: fxLabel(sp),
    runner: RUNNER,
    build_seconds: Math.round(buildSeconds * 10) / 10,
    budget: { effect: effectBudget, adapter: FX_ADAPTER_MAX },
    n_params: desc[2]!,
    cases,
  };
}

export function fxDescription(built: ReturnType<typeof buildFx>, symbol: string, n = 6): number[] {
  const at = built.data[symbol];
  for (const init of built.inits)
    if (at !== undefined && init.address <= at && at < init.address + init.bytes.length) {
      const view = new DataView(init.bytes.buffer, init.bytes.byteOffset, init.bytes.byteLength);
      return Array.from({ length: n }, (_, k) => view.getUint32(at - init.address + 4 * k, true));
    }
  throw new Error(`no data symbol ${symbol}`);
}
