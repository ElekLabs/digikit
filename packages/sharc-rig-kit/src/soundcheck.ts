/**
 * Sound checks of a module: `modules/<kind>/<name>/tests/rig/*.toml` (docs/TESTING.md "Sound checks").
 *
 * A file holds `[[case]]` tables of a machine: a case plays notes through core/dsp-voice (`[[case.step]]`: note, velocity, parameter words by
 * manifest id, blocks, trigger, release). Effects have test files in TypeScript (`tests/dsp/*.dsp.ts`, packages/dsp-test). Every block is held to the implicit rules (the call returns, the context registers and the guard are fine, the module
 * wrote only its own memory, the output is finite); the `[[case.check]]` tables add the sound: level, pitch, decay, tones, the comparison
 * with a reference table. A check names its `kind` and may limit itself to `blocks = [first, end)` of the case.
 */
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { FS, decayTime, maxAbsDiff, mean, peak, pitchByBandpass, pitchByCrossings, rms } from '@digi/signal';
import { readF32, wordsHash } from './analysis.ts';
import { classify, fingerprintFile, readRef, rigKey, writeRef, cacheDir } from './fingerprint.ts';
import {
  asV1,
  compare,
  DEFAULT_TOLERANCE,
  measure,
  readPin,
  writePin,
  type CompareMeasurements,
  type FingerprintV2,
} from './pcmpin.ts';
import { plotPng, writePng, writeWav } from './plot.ts';
import { REC, RECORDS, nw } from './context.ts';
import { PLANE_L, PLANE_R, TOKEN, publish, writePlanes } from './samplepool.ts';
import { MachineRig } from './machine.ts';
import type { RigOpener } from './ops.ts';
import { linkedSha256 } from './place.ts';
import { DEVICES, claimedVoiceCost, machineSpec, type Device } from './spec.ts';
import { errorText } from '@digi/error-text';

export type Toml = Record<string, unknown>;

export interface Check extends Toml {
  kind: string;
  /** `[first, end)` blocks of the case */
  blocks?: [number, number];
}

export interface Step extends Toml {
  note?: number;
  vel?: number;
  params?: Record<string, number>;
  blocks?: number;
  trigger?: boolean;
  release?: boolean;
  /** poke DM words before the first block: `[target, word offset, value]`, the target `rec` or `ctl` (the record or the control words of the first pool entry) */
  pokes?: [string, number, number][];
  /** DT2: write the voice record's word +0x1b8 (ACTIVE and the mark) before the first block: 0 makes the voice idle */
  record_word?: number;
}

/** A sample-pool entry published before the first block (a machine that plays a sample: the planes and the record, `ready` last). */
export interface Pool extends Toml {
  index: number;
  frames: number;
  rate: number;
  channels: number;
  token?: number;
  /** a file of int16 words: the left plane, then the right plane (none for mono), `frames` each */
  planes: string;
  /** byte addresses of the planes (the defaults of samplepool.ts) */
  plane_l?: number;
  plane_r?: number;
}

export interface RigCase {
  name: string;
  device?: string[];
  context?: 'friendly' | 'hostile';
  /** a machine case starts with poisoned (NaN) bss and voice state; `false` zeroes them and needs `poison_reason` */
  poison?: boolean;
  poison_reason?: string;
  track?: number;
  /** a machine that publishes its playhead: the track the rig selects (as the ColdFire does through window 3); `playhead` checks read the published word after each block */
  playhead_track?: number;
  /** DT2: also render the odd voice of the pair after each block (a stereo machine's right channel) */
  right?: boolean;
  /** the case gives `pitch` as the stock tune word of the DT2 (a semitone for each 256 around 0x4000); the peer voice reads PITCH in the module's own units (3/2048 of a semitone for each unit) */
  pitch_on_tune?: boolean;
  pool?: Pool[];
  /** the data symbol of the pool's control sets: after every block the count word of the first entry must be 0 */
  pool_ctl?: string;
  step?: Step[];
  input?: Toml;
  check: Check[];
  [key: string]: unknown;
}

export interface RigFile {
  case: RigCase[];
}

/** What a case produced, block by block. */
export interface Trace {
  /** per block, the voice's 32 output samples */
  out: number[][];
  instructions: number[];
  /** a machine's voice cost in its module.toml for the device (`machines.voice_cost`), if it claims one */
  claimedCost?: number;
  /** per block, a machine's voice record word (ACTIVE and mark) */
  active: number[];
  /** the first break of an implicit rule, or null */
  failure: string | null;
  linkedSha256?: string;
  /** a machine's odd voice (DT2, `right = true`): the right channel, 32 samples a block */
  right?: number[][];
  /** a machine with a sample pool: the six cursor words of the voice's state block after each block */
  cursor?: (number | null)[][];
  /** a machine that publishes its playhead: the word `_dk_playhead` after each block (the rig clears it afterwards, as the block tail of core/dsp-link does) */
  playhead?: number[];
}

export interface CheckResult {
  case: string;
  device: string;
  kind: string;
  ok: boolean;
  message: string;
}

/** A case names its devices as `device` or `devices` (the second is the key the device-literal check lets a file hold). */
export function loadRigFile(file: string): RigFile {
  const rig = parse(readFileSync(file, 'utf8')) as unknown as RigFile;
  const seen = new Set<string>();
  for (const c of rig.case) {
    if (seen.has(c.name)) throw new Error(`${file}: duplicate case name "${c.name}"`);
    seen.add(c.name);
  }
  for (const c of rig.case as (RigCase & { devices?: string[] })[]) {
    if (c.devices) c.device = c.devices;
  }
  return rig;
}

/** The cases to run: all of them, or only the one of that name. */
export const selectCases = <C extends { name: string }>(cases: readonly C[], only?: string): C[] =>
  only === undefined ? [...cases] : cases.filter((c) => c.name === only);

const num = (c: Toml, key: string, fallback?: number): number => {
  const v = c[key];
  if (typeof v === 'number') return v;
  if (fallback !== undefined) return fallback;
  throw new Error(`the check needs a number "${key}"`);
};

const hasNum = (c: Toml, key: string): boolean => typeof c[key] === 'number';

/** Samples of the blocks `[first, end)`, as one array. */
function slice(blocks: readonly number[][], range?: [number, number]): number[] {
  return blocks.slice(range?.[0] ?? 0, range?.[1] ?? blocks.length).flat();
}

// ---- running a case -------------------------------------------------------------------------------------------------------------

export interface RunOptions {
  open?: RigOpener;
  onCase?: (evidence: RigCaseEvidence) => void;
  /** Run only the case of this name (a suite test runs its own case, so a test timeout bounds one case, not the whole file). */
  only?: string;
}

const words = (params: Record<string, number>): [string, number][] => Object.entries(params);

async function runMachine(
  module: string,
  device: Device,
  c: RigCase,
  dir: string,
  o: RunOptions,
  fillSeed?: number,
): Promise<Trace> {
  const spec = machineSpec(module, device);
  if (!spec) throw new Error(`${module} is no machine for ${device}`);
  const rig = await MachineRig.open(spec, {
    recordStores: true,
    track: c.track ?? 0,
    poison: c.poison !== false,
    fillSeed,
    open: o.open,
  });
  const trace: Trace = {
    claimedCost: claimedVoiceCost(module, device),
    out: [],
    right: [],
    cursor: [],
    playhead: [],
    instructions: [],
    active: [],
    failure: null,
  };
  try {
    if (o.onCase) trace.linkedSha256 = linkedSha256(rig.built);
    const steps: Step[] = c.step ?? [{}];
    const poolAt = (target: string, off: number): number => {
      const entry = c.pool?.[0];
      if (!entry) throw new Error('a poke of rec or ctl needs a pool entry');
      if (target === 'rec') return nw(rig.built.data[spec.sampleRecords!]!) + 8 * entry.index + off;
      if (target === 'ctl') return nw(rig.built.data[c.pool_ctl!]!) + 4 * entry.index + off;
      throw new Error(`unknown poke target ${target}`);
    };
    for (const p of c.pool ?? []) {
      const pcm = readI16(readFileSync(path.join(dir, p.planes)));
      const left = pcm.slice(0, p.frames);
      const right = p.channels === 1 ? left : pcm.slice(p.frames, 2 * p.frames);
      const [pl, pr] = [
        p.plane_l === undefined ? PLANE_L : nw(p.plane_l),
        p.plane_r === undefined ? PLANE_R : nw(p.plane_r),
      ];
      writePlanes((a, w) => rig.poke(a, w), left, right, pl, pr);
      publish(
        (a, w) => rig.poke(a, w),
        nw(rig.built.data[spec.sampleRecords!]!),
        p.index,
        p.frames,
        p.rate,
        p.channels,
        p.token ?? TOKEN,
        pl,
        pr,
      );
    }
    const extra: [number, number][] = [[rig.built.state, 6]];
    if (c.pool_ctl) extra.push([rig.built.data[c.pool_ctl]! + 4 * 4 * (c.pool?.[0]?.index ?? 0) + 4, 1]);
    const phWord = c.playhead_track === undefined ? undefined : rig.built.data._dk_playhead;
    if (c.playhead_track !== undefined) {
      if (phWord === undefined)
        throw new Error(`${c.name}: playhead_track on a module that does not use dk_playhead.inc`);
      rig.poke(nw(rig.built.data._dk_playhead_sel!), c.playhead_track + 1);
      extra.push([phWord, 1]);
    }
    let first = true;
    for (const step of steps) {
      for (const [target, off, value] of step.pokes ?? []) rig.poke(poolAt(target, off), value);
      if (step.params) rig.setParams(words(step.params));
      if (step.note !== undefined || step.vel !== undefined || first) rig.setNote(step.note ?? 60, step.vel ?? 100);
      first = false;
      if (step.record_word !== undefined) rig.poke(nw(RECORDS + rig.voice * REC + 0x1b8), step.record_word);
      if (step.release) rig.release();
      const trigger = step.trigger ?? !step.release;
      for (let k = 0; k < (step.blocks ?? 1); k++) {
        if (k === 0 && trigger) rig.trigger();
        const b = await rig.block(c.context === 'friendly' ? 'friendly' : undefined, extra);
        trace.out.push(b.samples);
        trace.cursor!.push(b.extra[0] ?? []);
        if (phWord !== undefined) {
          trace.playhead!.push(b.extra.at(-1)?.[0] ?? 0);
          rig.poke(nw(phWord), 0); // the block tail copies the word into the record and clears it
          rig.poke(nw(rig.built.data._dk_playhead_age!), 0);
        }
        if (c.right) trace.right!.push(await rig.oddBlock());
        if (c.pool_ctl && (b.extra[1]?.[0] ?? 0) !== 0 && trace.failure === null)
          trace.failure = `${c.name} block ${trace.out.length - 1}: the pool's count word is ${b.extra[1]![0]}, not 0`;
        trace.instructions.push(b.instructions);
        trace.active.push(b.active);
        trace.failure ??= implicitMachine(c.name, trace.out.length - 1, b, rig.stepLimit);
      }
    }
  } finally {
    await rig.close();
  }
  return trace;
}

function implicitMachine(
  name: string,
  k: number,
  b: Awaited<ReturnType<MachineRig['block']>>,
  limit: number,
): string | null {
  const at = `${name} block ${k}`;
  if (!b.returned) return `${at}: the call did not return within ${limit} steps (halt ${b.halt})`;
  if (b.faults) return `${at}: the runtime guard stepped in (${b.faults} fault(s))`;
  if (b.foreign.length) return `${at}: the module wrote memory it does not own (${b.foreign.join('; ')})`;
  if (b.contextBad.length) return `${at}: the context registers ${b.contextBad.join(',')} did not come back`;
  const bad = b.samples.findIndex((x) => !Number.isFinite(x));
  return bad < 0 ? null : `${at}: output sample ${bad} is not finite`;
}

// ---- the checks -----------------------------------------------------------------------------------------------------------------

/** int16 little-endian words. */
function readI16(bytes: Uint8Array): number[] {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return Array.from({ length: Math.floor(bytes.byteLength / 2) }, (_, i) => view.getInt16(2 * i, true));
}

function inRange(what: string, value: number, c: Toml): string | null {
  if (hasNum(c, 'min') && value < num(c, 'min')) return `${what} ${value} is below ${num(c, 'min')}`;
  if (hasNum(c, 'max') && value > num(c, 'max')) return `${what} ${value} is above ${num(c, 'max')}`;
  return null;
}

/** The signal a check looks at: the output blocks of its range, the odd voice's for `channel = "right"`. */
function signal(t: Trace, c: Check): number[] {
  return slice(c.channel === 'right' ? (t.right ?? []) : t.out, c.blocks);
}

/** Writes `out.wav` and `plot.png` of a rig output that differs from its pin into `out/rig/<key>/`; returns the line that names them. */
function rigArtifacts(key: string, x: readonly number[], pinBands: readonly number[], verdict: string): string {
  const out = cacheDir(key);
  writeWav(path.join(out, 'out.wav'), x);
  writePng(path.join(out, 'plot.png'), plotPng(key, `PIN DIFFERS  ${verdict}`, x, readRef(key), pinBands));
  return `plot and WAV: ${out}/plot.png, out.wav`;
}

export interface CheckMeasurements {
  observed: Toml;
  expected: Toml;
  reference?: Toml;
}

function seriesRange(values: readonly number[]) {
  let min = Infinity;
  let max = -Infinity;
  for (const value of values) {
    min = Math.min(min, value);
    max = Math.max(max, value);
  }
  return { count: values.length, min: values.length ? min : null, max: values.length ? max : null };
}

function fingerprintSummary(fp: FingerprintV2) {
  const { rate, channels, frames, onset, peak_db, stereo, periodic, bandDb } = fp;
  return {
    rate,
    channels,
    frames,
    onset,
    peak_db,
    stereo,
    periodic,
    bandDb,
    rms_db: { window: fp.rms_window, ...seriesRange(fp.rms_db) },
    ...(fp.block_rms ? { block_rms: { window: fp.block, ...seriesRange(fp.block_rms) } } : {}),
  };
}

/** The first message of a check that fails, or null. Optionally retain the values used by that check. */
export function evaluate(t: Trace, c: Check, dir: string, key?: string, evidence?: CheckMeasurements): string | null {
  const x = (): number[] => signal(t, c);
  const observed = (values: Toml): void => {
    if (evidence) Object.assign(evidence.observed, values);
  };
  const expected = (values: Toml): void => {
    if (evidence) Object.assign(evidence.expected, values);
  };
  switch (c.kind) {
    case 'rms': {
      const value = rms(x());
      observed({ rms: value });
      return inRange('RMS', value, c);
    }
    case 'peak': {
      const value = peak(x());
      observed({ peak: value });
      return inRange('peak', value, c);
    }
    case 'dc': {
      const dc = mean(x());
      observed({ dc });
      return Math.abs(dc) > num(c, 'max') ? `DC offset ${dc} is beyond ${num(c, 'max')}` : null;
    }
    case 'no-clip': {
      const value = peak(x());
      const limit = num(c, 'limit', 1);
      observed({ peak: value });
      expected({ limit });
      return value > limit ? `peak ${value} clips at ${limit}` : null;
    }
    case 'finite': {
      const samples = x();
      const firstNonFinite = samples.findIndex((v) => !Number.isFinite(v));
      const finite = firstNonFinite < 0;
      observed({ finite, ...(finite ? {} : { firstNonFinite, value: samples[firstNonFinite] }) });
      expected({ finite: true });
      return finite ? null : 'a sample is not finite';
    }
    case 'silent-after': {
      const after = slice(t.out, [num(c, 'block'), t.out.length]);
      const top = peak(after);
      observed({ peak: top });
      expected({ max: num(c, 'max', 0) });
      return top > num(c, 'max', 0) ? `the signal is not silent after block ${num(c, 'block')}: peak ${top}` : null;
    }
    case 'decay-time': {
      const s = decayTime(x(), num(c, 'db'));
      observed({ seconds: s });
      if (s === null) return `the level never falls below ${num(c, 'db')} dB of its peak`;
      return inRange(`decay to ${num(c, 'db')} dB takes (s)`, s, c);
    }
    case 'pitch-hz': {
      const want = hasNum(c, 'expect') ? num(c, 'expect') : 440 * 2 ** ((num(c, 'note') - 69) / 12);
      const skip = hasNum(c, 'skip_periods') ? Math.floor((num(c, 'skip_periods') * FS) / want) : 0;
      expected({ hz: want, cents: num(c, 'cents', 1), method: c.method ?? 'crossings' });
      const y = x().slice(skip);
      const got = c.method === 'bandpass' ? pitchByBandpass(y, want) : pitchByCrossings(y);
      const cents = 1200 * Math.log2(got / want);
      observed({ hz: got, cents, skippedSamples: skip });
      return Math.abs(cents) < num(c, 'cents', 1)
        ? null
        : `pitch ${got} Hz is ${cents.toFixed(3)} cents from ${want} Hz (limit ${num(c, 'cents', 1)})`;
    }
    case 'matches-table': {
      const want = readF32(readFileSync(path.join(dir, String(c.file))));
      const got = signal(t, c);
      observed({ samples: got.length });
      expected({ samples: want.length });
      if (got.length !== want.length) return `the table has ${want.length} samples, the run ${got.length}`;
      const d = maxAbsDiff(got, want);
      observed({ maxAbsDiff: d });
      return d <= num(c, 'atol')
        ? null
        : `the largest difference to ${String(c.file)} is ${d} (limit ${num(c, 'atol')})`;
    }
    case 'same-as': {
      // Tolerant pin (fingerprint v2, `exact` not set): the fingerprint with its tolerances decides. Exact pin, a v1 fingerprint or none: the hash decides.
      const samples = x();
      const h = wordsHash(samples);
      const pin = key ? readPin(fingerprintFile(dir, key)) : null;
      const exact = c.exact === true || (pin?.version === 2 && pin.exact !== undefined);
      observed({ sha256: h });
      if (pin?.version === 2 && !exact) {
        const got = measure(samples, { blockRms: true }).fp;
        const measurements: CompareMeasurements | undefined = evidence ? {} : undefined;
        const diffs = compare(pin, got, { measurements });
        if (evidence) {
          evidence.reference = { declaredSha256: c.sha256 };
          delete evidence.expected.sha256;
          delete evidence.expected.exact;
          observed({ fingerprint: fingerprintSummary(got), rmsComparison: measurements, differences: diffs });
          expected({
            mode: 'fingerprint',
            fingerprint: fingerprintSummary(pin),
            tolerance: { ...DEFAULT_TOLERANCE, ...pin.tolerance },
          });
        }
        if (diffs.length === 0) return null;
        return `${diffs.join('; ')}\n  ${rigArtifacts(key!, samples, pin.bandDb, diffs[0]!)}`;
      }
      expected({ mode: 'sha256' });
      if (h === String(c.sha256)) return null;
      const mismatch = `the words hash is ${h}, the pin is ${String(c.sha256)}`;
      if (!key) return mismatch;
      const diffs = pin?.version === 2 ? compare(pin, measure(samples, { blockRms: true }).fp) : [];
      const more = diffs.length
        ? `\n  fingerprint: ${diffs.join('; ')}`
        : pin?.version === 2
          ? '\n  fingerprint: equal within tolerance (only bits differ)'
          : '';
      return `${mismatch}${more}\n  ${classify(samples, readRef(key), asV1(pin)).line}`;
    }
    case 'instructions': {
      const b =
        c.of === 'first'
          ? t.instructions.slice(0, 1)
          : c.of === 'idle'
            ? t.instructions.slice(-1)
            : t.instructions.slice(1);
      const worst = Math.max(...b);
      observed({ worstBlock: worst, blocks: b.length });
      expected({ of: c.of ?? 'steady' });
      // `max = "claim"`: the voice cost that the module's manifest claims for the device
      const max = c.max === 'claim' ? t.claimedCost : num(c, 'max');
      if (max === undefined) return 'the module claims no voice cost for this device';
      return worst <= max
        ? null
        : `${worst} instructions in a block (${typeof c.of === 'string' ? c.of : 'steady'}), limit ${max}`;
    }
    case 'cursor': {
      // a word of the voice's state block after `block`: `equals`, within `tol` (the word read as signed with `signed`)
      let v = t.cursor?.[num(c, 'block')]?.[num(c, 'index')];
      observed({ word: v ?? null });
      if (v === undefined || v === null) return `no cursor word ${num(c, 'index')} after block ${num(c, 'block')}`;
      if (c.signed === true && v >= 2 ** 31) v -= 2 ** 32;
      observed({ word: v });
      expected({ tol: num(c, 'tol', 0) });
      return Math.abs(v - num(c, 'equals')) <= num(c, 'tol', 0)
        ? null
        : `cursor word ${num(c, 'index')} is ${v}, wanted ${num(c, 'equals')} (tolerance ${num(c, 'tol', 0)})`;
    }
    case 'playhead': {
      // the word the voice published in `block` (or in each block of `blocks = [first, end)`) unpacked as dkrt_abi::playhead does: `active` (default true) and, when active, the
      // frame: `frame`, or the voice's own cursor word `cursor_index` of that block (the state block word the kernel advances), and the slot `slot` (default 0): the pool entry that
      // sounds. Bits 29 and 30 are the block tail's, which the rig stands in for without them.
      const [first, end] = c.blocks ? [c.blocks[0], c.blocks[1]] : [num(c, 'block'), num(c, 'block') + 1];
      const want = c.active !== false;
      for (let k = first; k < end; k++) {
        const word = t.playhead?.[k];
        if (word === undefined) return `no playhead word after block ${k}`;
        const active = word >>> 31 === 1;
        const frame = word & 0x1ffffff;
        const slot = (word >>> 25) & 15;
        observed({ word, active, frame, slot });
        expected({ active: want });
        if (active !== want)
          return `the playhead is ${active ? 'active' : 'not active'} after block ${k}, wanted ${want ? 'active' : 'not active'}`;
        if (!active) {
          if (word !== 0) return `an inactive playhead word is ${word}, not 0`;
          continue;
        }
        if (slot !== num(c, 'slot', 0)) return `the playhead word names slot ${slot}, wanted ${num(c, 'slot', 0)}`;
        if ((word >>> 29) & 3) return `the voice set the generation bits of the playhead word`;
        const cursor = c.cursor_index === undefined ? undefined : t.cursor?.[k]?.[num(c, 'cursor_index')];
        const wanted = cursor ?? num(c, 'frame');
        expected({ active: want, frame: wanted });
        if (frame !== wanted) return `the playhead frame is ${frame} after block ${k}, wanted ${wanted}`;
      }
      return null;
    }
    case 'jumps': {
      // steps between two samples above `above` (a moved cursor on a ramp sample): at most `max`, at most `per_second` at 48 kHz, and never three in a row exactly one
      // block of 32 apart, which is a cursor moved in every block
      const y = x();
      const steps = y.flatMap((v, i) => (i > 0 && Math.abs(v - y[i - 1]!) > num(c, 'above') ? [i] : []));
      // one move of the cursor: the steps a few samples apart are its seam, interpolated over more than one sample
      const at = steps.filter((v, i) => i === 0 || v - steps[i - 1]! > 8);
      const blockRate = at.filter((v, i) => i > 1 && v - at[i - 1]! === 32 && at[i - 1]! - at[i - 2]! === 32).length;
      const perSecond = Math.round((at.length * 48000) / y.length);
      observed({ jumps: at.length, blockRate, perSecond });
      expected({ max: num(c, 'max'), blockRate: 0, per_second: num(c, 'per_second') });
      if (blockRate) return `${blockRate} jumps come one block apart, in a row`;
      if (at.length > num(c, 'max')) return `${at.length} jumps, at most ${num(c, 'max')} wraps`;
      return perSecond <= num(c, 'per_second') ? null : `${perSecond} jumps a second, at most ${num(c, 'per_second')}`;
    }
    case 'residual': {
      // the difference to a table (the exact model): its level under the table's own, `max_db` over the whole case and `block_db` for each of the 32 places
      // in a block, so that an error that repeats with the block shows even when it is one sample of 32
      const y = x();
      const want = Array.from(readF32(readFileSync(path.join(dir, String(c.file)))));
      if (want.length !== y.length) return `${y.length} samples, the table has ${want.length}`;
      const power = (v: readonly number[]): number => v.reduce((a, b) => a + b * b, 0) / v.length;
      const e = y.map((v, i) => v - want[i]!);
      const db = (p: number): number => (p > 0 ? 10 * Math.log10(p / power(want)) : -200);
      const all = db(power(e));
      const places = Array.from({ length: 32 }, (_, k) => db(power(e.filter((_value, at) => at % 32 === k))));
      const block = Math.max(...places);
      observed({ all, block });
      expected({ max_db: num(c, 'max_db'), block_db: num(c, 'block_db') });
      if (block > num(c, 'block_db'))
        return `the difference repeats with the block at ${block.toFixed(1)} dB, at most ${num(c, 'block_db')} dB`;
      return all <= num(c, 'max_db')
        ? null
        : `the difference is at ${all.toFixed(1)} dB, at most ${num(c, 'max_db')} dB`;
    }
    case 'voice-active': {
      const a = t.active[num(c, 'block')];
      const active = a !== undefined && (a & 0xff) !== 0;
      observed({ active, word: a ?? null });
      expected({ active: true });
      return active ? null : `the voice is not active after block ${num(c, 'block')}`;
    }
    case 'tone-fit': {
      // the amplitude of a sine of `freq` fitted by least squares (sine and cosine, no window) to the blocks of the range
      const y = x();
      const first = (c.blocks?.[0] ?? 0) * 32;
      const w = (2 * Math.PI * num(c, 'freq')) / FS;
      let [ss, sc, cc, sy, cy] = [0, 0, 0, 0, 0];
      y.forEach((v, i) => {
        const s = Math.sin(w * (first + i));
        const co = Math.cos(w * (first + i));
        ss += s * s;
        sc += s * co;
        cc += co * co;
        sy += s * v;
        cy += co * v;
      });
      const det = ss * cc - sc * sc;
      const amp = Math.hypot((sy * cc - cy * sc) / det, (cy * ss - sy * sc) / det);
      observed({ amplitude: amp });
      return Math.abs(amp - num(c, 'amp')) <= num(c, 'tol')
        ? null
        : `the fitted amplitude at ${num(c, 'freq')} Hz is ${amp}, wanted ${num(c, 'amp')} (tolerance ${num(c, 'tol')})`;
    }
    case 'sample-at': {
      const v = t.out[num(c, 'block')]?.[num(c, 'index', 0)];
      observed({ sample: v ?? null });
      expected({ index: num(c, 'index', 0) });
      if (v === undefined) return `block ${num(c, 'block')} has no sample ${num(c, 'index', 0)}`;
      return Math.abs(v) <= num(c, 'max')
        ? null
        : `sample ${num(c, 'index', 0)} of block ${num(c, 'block')} is ${v}, limit ${num(c, 'max')}`;
    }
    case 'differs': {
      const a = slice(t.out, c.blocks);
      const other = slice(t.out, c.other as [number, number]);
      const diff = maxAbsDiff(a, other);
      observed({ maxAbsDiff: diff });
      expected({ equal: false });
      return diff > 0 ? null : 'the two block ranges are equal';
    }
    case 'voice-ends': {
      // the voice record's ACTIVE byte goes to 0 within `within` blocks, not before block `after`, and the mark is cleared with it
      const at = t.active.findIndex((a) => (a & 0xff) === 0);
      observed({ endedAtBlock: at < 0 ? null : at, word: t.active[at] ?? null });
      expected({ after: num(c, 'after', 0), noteOnMark: 0 });
      if (at < 0) return 'the voice never ended';
      if (at <= num(c, 'after', 0)) return `the voice ended already in block ${at}`;
      if (at > num(c, 'within')) return `the voice ended only in block ${at} (limit ${num(c, 'within')})`;
      return (t.active[at]! & 0xff00) === 0 ? null : 'the note-on mark is not cleared when the voice ends';
    }
    default:
      throw new Error(`unknown check kind "${c.kind}"`);
  }
}

/** The second fill of a machine case: a seeded integer pattern in all module state, next to the NaN fill of the first run. */
export const FILL_SEED = 0x5eed1234;

/** The first difference between the runs of two fills, or null: the output does not depend on the initial state. */
export function stateDependence(a: Trace, b: Trace, observed?: Toml): string | null {
  for (const key of ['out', 'right'] as const) {
    const x = a[key] ?? [];
    const y = b[key] ?? [];
    for (let k = 0; k < Math.max(x.length, y.length); k++)
      for (let i = 0; i < Math.max(x[k]?.length ?? 0, y[k]?.length ?? 0); i++)
        if (!Object.is(x[k]?.[i], y[k]?.[i])) {
          if (observed)
            Object.assign(observed, {
              outputEqual: false,
              channel: key,
              block: k,
              sample: i,
              nanFill: x[k]?.[i] ?? null,
              seededFill: y[k]?.[i] ?? null,
            });
          return `the output depends on the initial state: ${key} block ${k} sample ${i} is ${x[k]?.[i]} with NaN words and ${y[k]?.[i]} with a seeded integer fill`;
        }
  }
  if (observed) observed.outputEqual = true;
  return null;
}

type DetailedCheck = CheckResult & CheckMeasurements;

export interface RigCaseEvidence {
  case: string;
  device: string | null;
  tap: 'voice' | 'voice-stereo';
  status: 'pass' | 'fail' | 'skip' | 'error';
  message?: string;
  settings: Omit<RigCase, 'name' | 'check'>;
  linkedSha256?: string;
  counts?: ReturnType<typeof counts>;
  seededFillCounts?: ReturnType<typeof counts>;
  checks: DetailedCheck[];
}

function counts(t: Trace) {
  const { instructions } = t;
  return {
    blocks: t.out.length,
    instructionUnit: 'rig-instruction' as const,
    instructionScope: t.right?.length ? 'primary voice only' : 'voice call',
    totalInstructions: instructions.reduce((total, next) => total + next, 0),
    firstBlockInstructions: instructions[0] ?? null,
    worstBlockInstructions: instructions.reduce<number | null>(
      (worst, next) => (worst === null ? next : Math.max(worst, next)),
      null,
    ),
  };
}

/** Run every case of a file for the devices it names (both when it names none) and check it. */
export async function runRigFile(module: string, file: string, o: RunOptions = {}): Promise<CheckResult[]> {
  const dir = path.dirname(file);
  const results: CheckResult[] = [];
  for (const c of selectCases(loadRigFile(file).case, o.only)) {
    const { name, check: checks, ...declared } = c;
    const tap = c.right ? 'voice-stereo' : 'voice';
    const settings = { ...declared, step: c.step ?? [{}] };
    const requested = c.device ?? [...DEVICES];
    const devices = requested.filter((d): d is Device => (DEVICES as readonly string[]).includes(d));
    if (o.onCase) {
      for (const device of requested.filter((d) => !(DEVICES as readonly string[]).includes(d)))
        o.onCase({ case: name, device, tap, settings, status: 'skip', message: 'Unsupported rig device.', checks: [] });
      if (requested.length === 0)
        o.onCase({
          case: name,
          device: null,
          tap,
          settings,
          status: 'skip',
          message: 'No device selected.',
          checks: [],
        });
    }
    for (const device of devices) {
      const at = { case: name, device };
      const detail: RigCaseEvidence = { ...at, tap, settings, status: 'pass', checks: [] };
      const add = (kind: string, failure: string | null, evidence?: CheckMeasurements) => {
        const result = { ...at, kind, ok: failure === null, message: failure ?? '' };
        results.push(result);
        if (o.onCase && evidence) detail.checks.push({ ...result, ...evidence });
      };
      try {
        const t = await runMachine(module, device, c, dir, o);
        if (o.onCase) {
          detail.counts = counts(t);
          detail.linkedSha256 = t.linkedSha256;
        }
        add('implicit rules', t.failure, {
          observed: { passed: t.failure === null },
          expected: { passed: true },
        });
        if (c.poison !== false) {
          const other = await runMachine(module, device, c, dir, o, FILL_SEED);
          const observed: Toml = {};
          if (o.onCase) detail.seededFillCounts = counts(other);
          add('initial state', stateDependence(t, other, o.onCase ? observed : undefined), {
            observed,
            expected: { outputEqual: true, seed: FILL_SEED },
          });
        }
        for (const check of checks ?? []) {
          const evidence = o.onCase ? { observed: {}, expected: { ...check } } : undefined;
          if (evidence) delete (evidence.expected as Toml).kind;
          let failure: string | null;
          try {
            failure = evaluate(t, check, dir, rigKey(module, device, name), evidence);
          } catch (error) {
            failure = errorText(error);
          }
          add(check.kind, failure, evidence);
        }
        if (detail.checks.some((check) => !check.ok)) detail.status = 'fail';
        if (t.out.length === 0) {
          if (detail.status === 'pass') detail.status = 'skip';
          detail.message = 'The rig returned no blocks.';
        }
      } catch (error) {
        if (!o.onCase) throw error;
        detail.status = 'error';
        detail.message = errorText(error);
      }
      o.onCase?.(detail);
    }
  }
  return results;
}

/**
 * Write the pins of a file: run every case that has a `same-as` check and put the words hash of the check's signal into its `sha256` line.
 * A case with such a check names one device. So the n-th `sha256 = "..."` line of the file belongs to the n-th `same-as` check in file order.
 * Returns the hashes written, as `case [device] hash`. This is the only writer of a rig reference pin: a changed pin is a re-pin and needs review.
 */
export async function pinRigFile(module: string, file: string, o: RunOptions = {}): Promise<string[]> {
  const dir = path.dirname(file);
  const hashes: (string | null)[] = [];
  const lines: string[] = [];
  const errors: string[] = [];
  for (const c of loadRigFile(file).case) {
    const pins = (c.check ?? []).filter((k) => k.kind === 'same-as');
    if (pins.length === 0) continue;
    const devices = (c.device ?? [...DEVICES]).filter((d): d is Device => (DEVICES as readonly string[]).includes(d));
    if (devices.length !== 1)
      throw new Error(`${c.name}: a machine case with a same-as check names exactly one device`);
    try {
      const t = await runMachine(module, devices[0]!, c, dir, o);
      if (t.failure !== null) throw new Error(t.failure);
      if (c.poison !== false) {
        const why = stateDependence(t, await runMachine(module, devices[0]!, c, dir, o, FILL_SEED));
        if (why !== null) throw new Error(why);
      }
      for (const k of pins) {
        const x = signal(t, k);
        const h = wordsHash(x);
        const key = rigKey(module, devices[0]!, c.name);
        const file = fingerprintFile(dir, key);
        // the tolerance of the pin that is replaced stays; `exact = true` on the check keeps the hash in the pin
        writePin(file, measure(x, { blockRms: true }).fp, { exactSha256: k.exact === true ? h : undefined });
        writeRef(key, x);
        hashes.push(h);
        lines.push(`${c.name} [${devices[0]}] ${h}`);
      }
    } catch (e) {
      // the case keeps its pin line; the failure is reported after the others are written
      for (let q = 0; q < pins.length; q++) hashes.push(null);
      errors.push(`${c.name} [${devices[0]}]: ${(e as Error).message}`);
    }
  }
  let n = 0;
  const text = readFileSync(file, 'utf8').replace(/^sha256 = "(.*)"$/gm, (line) => {
    const h = hashes[n++];
    return h === null || h === undefined ? line : `sha256 = "${h}"`;
  });
  if (n !== hashes.length) throw new Error(`${file} has ${n} sha256 lines for ${hashes.length} same-as checks`);
  writeFileSync(file, text);
  if (errors.length) throw new Error(`not pinned:\n  ${errors.join('\n  ')}\n(pinned: ${lines.length})`);
  return lines;
}

/**
 * The report of a file: for every case with a `same-as` check, `out/rig/<key>/out.wav`, `ref.wav` (when the cache holds the pinned output) and `plot.png`,
 * and one verdict line (`classify`). Runs the cases; changes nothing in the repository.
 */
export async function reportRigFile(module: string, file: string, o: RunOptions = {}): Promise<string[]> {
  const dir = path.dirname(file);
  const lines: string[] = [];
  for (const c of loadRigFile(file).case) {
    const pins = (c.check ?? []).filter((k) => k.kind === 'same-as');
    if (pins.length === 0) continue;
    const device = (c.device ?? [...DEVICES])[0] as Device;
    const key = rigKey(module, device, c.name);
    try {
      const t = await runMachine(module, device, c, dir, o);
      const x = signal(t, pins[0]!);
      const ref = readRef(key);
      const same = wordsHash(x) === String(pins[0]!.sha256);
      const pin = readPin(fingerprintFile(dir, key));
      const v = classify(x, ref, asV1(pin));
      const diffs = pin?.version === 2 ? compare(pin, measure(x, { blockRms: true }).fp) : [];
      const tolerant = pin?.version === 2 && pin.exact === undefined && pins[0]!.exact !== true;
      const verdict = tolerant ? (diffs.length ? `PIN DIFFERS: ${diffs.join('; ')}` : 'within the tolerances') : '';
      const out = cacheDir(key);
      writeWav(path.join(out, 'out.wav'), x);
      if (ref) writeWav(path.join(out, 'ref.wav'), ref);
      writePng(
        path.join(out, 'plot.png'),
        plotPng(
          `${module} ${device} ${c.name}`,
          `${same ? 'PIN MATCHES' : 'PIN DIFFERS'}  ${v.line}`,
          x,
          ref,
          pin?.bandDb ?? null,
        ),
      );
      lines.push(
        `${key}: ${same ? 'pin matches' : 'PIN DIFFERS'}; ${v.line}${verdict ? `\n  fingerprint: ${verdict}` : ''}\n  ${path.join(out, 'plot.png')}`,
      );
    } catch (e) {
      lines.push(`${key}: not run: ${(e as Error).message}`);
    }
  }
  return lines;
}
