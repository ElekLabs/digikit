import { expect, test } from 'vitest';
import type { Device, Session } from '@digi/test-support';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { REDRAW, type Rt } from '@digi/regression/runtime/panel-waits.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';

/**
 * core/direct-jump under rapid picks: A/B/A/B once a step, several a step, at random places in the step (late ones too), the same pattern again, patterns
 * of different lengths, a pattern at twice the speed, PER TRACK, at 120 and about 300 BPM. Device test because only the firmware shows it: the pattern page, the request ring, the tick
 * interrupt and the trig reads are firmware code. What is read: every pick (`cf.seq.fn.request_patterns`, probed), every trig read of track 1
 * (`cf.seq.fn.step_trig`, probed: the pattern and step each step plays) and the length of the tick interrupt (its entry and its `rte`, probed).
 * Checked per scenario: every pick reached the ring; the steps of track 1 are continuous (each read is the step after the last one, wrapped by the old
 * and the new length) and evenly spaced (no doubled or skipped step); each pick plays at the next or the second step (the latency in reads); the last pick
 * wins; the ring index is consumed afterwards.
 */

const JUMP = rootsOf('jump');
const anchor = (d: Device, name: string) => portAnchorAddress(d, FIRMWARE[d], name);
/** Byte offsets in a pattern (finding 161). */
const LEN = 0x1db74;
const MODE = 0x1db79;
const TRACK_LEN = 0x48c;
/** The pattern's speed index: 0 is 2x (3 ticks a step), 2 is 1x (6 ticks). */
const SPEED = 0x1db7a;
/** One tick of the sequencer time base; a step at 1x speed is 6 ticks. */
const TICK = 900000;
const STEP_TICKS = 6;
/** `rte` of the tick interrupt. */
const TICK_RTE = 0x1248;

async function u32(s: Session, addr: number): Promise<number> {
  const lo = (addr & ~3) >>> 0;
  const a = (await s.client.memPeek(lo))! >>> 0;
  if (lo === addr) return a;
  const b = (await s.client.memPeek(lo + 4))! >>> 0;
  const sh = (addr - lo) * 8;
  return ((a << sh) | (b >>> (32 - sh))) >>> 0;
}
const write = (s: Session, addr: number, hex: string) => s.client.call('mem.cf.write', { addr, hex });

/** A small deterministic generator for the pick times. */
function lcg(seed: number) {
  let x = seed >>> 0;
  return () => ((x = (Math.imul(x, 1664525) + 1013904223) >>> 0) / 2 ** 32);
}

interface Read {
  ic: number;
  pattern: number;
  step: number;
  /** The global step when the read ran. */
  global: number;
  /** The sequencer time base in ticks. */
  ticks: number;
}
interface Pick {
  ic: number;
  target: number;
}
interface Result {
  name: string;
  bpm: number;
  picks: number;
  latency: number[];
  maxLatencyMs: number;
  stepMs: number;
  breaks: string[];
  tickInsns: { median: number; max: number };
}

/** A pick: PTN, then the trig of the pattern (the pattern page closes after the pick). */
async function pick(rt: Rt, slot: number, holdMs: number) {
  await rt.ui.tap('PTN', { holdMs, until: { ms: 2, why: 'the pattern page opens on the key press' } });
  await rt.ui.tap(`TRIG ${slot + 1}`, { holdMs, until: { ms: 2, why: 'the pick is queued by the key press' } });
}

/**
 * One scenario: PLAY, picks at `gaps` (emulated ms between picks; slot of each from `slots`), three more steps, STOP, back to pattern 1.
 * `lengths(pattern, track)` gives the length a read is wrapped by.
 */
async function scenario(
  rt: Rt,
  d: Device,
  name: string,
  o: {
    bpm: number;
    stepMs: number;
    slots: number[];
    gaps: number[];
    holdMs: number;
    lengths: (pattern: number) => number;
    globalLength: (pattern: number) => number;
    perTrack?: (pattern: number) => boolean;
    /** Ticks a step of the pattern (6 when not given). */
    stepTicks?: (pattern: number) => number;
    /** The switch is off: the pick plays at the end of the pattern, so no latency is checked. */
    stock?: boolean;
  },
): Promise<Result> {
  const s = rt.session;
  const c = s.client;
  const base = anchor(d, 'cf.seq.value.pattern');
  const p1 = await u32(s, base);
  const slotPattern = (k: number) => p1 + k * 0x1db8c;
  await rt.ui.tap('PLAY', { until: { ms: 4 * o.stepMs, why: 'four steps of play before the picks' } });
  const tick = anchor(d, 'cf.seq.fn.tick');
  await c.pcProbeClear();
  await c.pcProbeSet({
    keep: 4000,
    probes: [
      { pc: anchor(d, 'cf.seq.fn.request_patterns'), label: 'pick', stack: 3 },
      { pc: anchor(d, 'cf.seq.fn.step_trig'), label: 'read', stack: 5, words: [anchor(d, 'cf.seq.value.step') & ~3, anchor(d, 'cf.seq.value.clock')] },
      { pc: tick, label: 'in' },
      { pc: tick + TICK_RTE, label: 'out' },
    ],
  });
  for (let i = 0; i < o.slots.length; i++) {
    await pick(rt, o.slots[i]!, o.holdMs);
    if (o.gaps[i]! > 0) await rt.ui.wait({ ms: o.gaps[i]!, why: 'the gap to the next pick' });
  }
  await rt.ui.wait({ ms: 3 * o.stepMs, why: 'three steps after the last pick' });
  const report = (await c.pcProbeReport()).probes;
  await c.pcProbeClear();
  const index = (await u32(s, anchor(d, 'cf.seq.value.request_index'))) | 0;
  const playing = await u32(s, base);
  await rt.ui.tap('STOP', { until: { ms: 100, why: REDRAW } });
  await rt.ui.tap('STOP', { until: { ms: 100, why: REDRAW } });
  await pick(rt, 0, 20);
  await rt.ui.wait({ ms: 200, why: REDRAW });

  const hits = (label: string) => report.find((p) => p.label === label)!;
  const words = (label: string) =>
    hits(label).hits.map((h) => ({ ic: h.icount, w: h.stack.map((x) => Number(x) >>> 0), g: Number(h.words[0] ?? 0) >>> 0, t: Number(h.words[1] ?? 0) >>> 0 }));
  const picks: Pick[] = words('pick').map((h, i) => ({ ic: h.ic, target: slotPattern(o.slots[i] ?? -1) }));
  const reads: Read[] = words('read')
    .filter((h) => h.w[1] === 0)
    .map((h) => ({ ic: h.ic, pattern: h.w[2]!, step: h.w[4]!, global: h.g >>> 16, ticks: Math.round(h.t / TICK) }));
  const breaks: string[] = [];
  if (hits('pick').count !== o.slots.length) breaks.push(`picks queued ${hits('pick').count} of ${o.slots.length}`);
  // continuity and spacing of track 1's reads (spacing in sequencer ticks: the instruction count is not linear in time)
  const gapsIc = reads.slice(1).map((r, i) => r.ic - reads[i]!.ic);
  const median = [...gapsIc].sort((a, b) => a - b)[gapsIc.length >> 1] ?? 1;
  for (let i = 1; i < reads.length; i++) {
    const a = reads[i - 1]!;
    const b = reads[i]!;
    // a PER TRACK pattern: the track goes on from its own step; otherwise every track is at the global step
    // (the end of a PER TRACK pattern's master length restarts every track, as stock: the same pattern is staged again from step 0)
    const restart = a.pattern === b.pattern && b.global === 0 && a.global + 1 === o.globalLength(a.pattern);
    const want = o.perTrack?.(b.pattern) && !restart ? ((a.step + 1) % o.lengths(a.pattern)) % o.lengths(b.pattern) : b.global;
    if (b.step !== want) breaks.push(`read ${i}: step ${a.step} -> ${b.step}, want ${want}`);
    if (b.step >= o.lengths(b.pattern)) breaks.push(`read ${i}: step ${b.step} past the length ${o.lengths(b.pattern)}`);
    const wantGlobal = ((a.global + 1) % o.globalLength(a.pattern)) % o.globalLength(b.pattern);
    if (b.global !== wantGlobal) breaks.push(`read ${i}: global ${a.global} -> ${b.global}, want ${wantGlobal}`);
    const g = (b.ticks - a.ticks) | 0;
    // a step is read one step ahead, so the gap before a read is a step of the pattern read two reads back (stock: a change takes its speed a step late)
    if (g !== (o.stepTicks?.((reads[i - 2] ?? a).pattern) ?? STEP_TICKS)) breaks.push(`read ${i}: ${g} ticks after the last`);
  }
  // latency: the reads of another pattern between a pick and the first read of its pattern (a later pick before that read supersedes it)
  const latency: number[] = [];
  let maxLatencyIc = 0;
  for (let k = 0; k < picks.length && !o.stock; k++) {
    const p = picks[k]!;
    const before = reads.filter((r) => r.ic < p.ic).at(-1);
    if (before && before.pattern === p.target) continue;
    const next = picks[k + 1]?.ic ?? Infinity;
    const first = reads.findIndex((r) => r.ic > p.ic && r.pattern === p.target);
    if (first < 0 || reads[first]!.ic > next) {
      const between = reads.filter((r) => r.ic > p.ic && r.ic < next).length;
      if (between >= 2) breaks.push(`pick ${k}: not played within ${between} steps`);
      continue;
    }
    latency.push(reads.filter((r) => r.ic > p.ic && r.ic < reads[first]!.ic).length);
    maxLatencyIc = Math.max(maxLatencyIc, reads[first]!.ic - p.ic);
  }
  const last = picks.at(-1);
  if (last && reads.at(-1)?.pattern !== last.target) breaks.push('the last pick does not play at the end');
  if (last && playing !== last.target) breaks.push('the playing pattern is not the last pick');
  if (index === -1 && last && playing !== last.target) breaks.push('the ring index stays -1');
  // the tick interrupt's length: each entry paired with the next rte
  const ins = hits('in').hits.map((h) => h.icount);
  const outs = hits('out').hits.map((h) => h.icount);
  const lens: number[] = [];
  let j = 0;
  for (const a of ins) {
    while (j < outs.length && outs[j]! < a) j++;
    if (j < outs.length) lens.push(outs[j]! - a);
  }
  lens.sort((a, b) => a - b);
  const r: Result = {
    name,
    bpm: o.bpm,
    picks: o.slots.length,
    latency,
    maxLatencyMs: Math.round((maxLatencyIc / median) * o.stepMs), // approximate: the instruction count is not linear in time
    stepMs: o.stepMs,
    breaks,
    tickInsns: { median: lens[lens.length >> 1] ?? 0, max: lens.at(-1) ?? 0 },
  };
  console.log(`DJS ${JSON.stringify({ ...r, reads: reads.length, latency: undefined, latHist: hist(latency) })}`);
  if (breaks.length) {
    console.log(`DJS breaks ${name}: ${breaks.slice(0, 12).join('; ')}`);
    console.log(`DJS reads ${name}: ${reads.map((r) => `${r.pattern === p1 ? 'A' : 'B'}${r.step}/${r.global}`).join(' ')}`);
  }
  return r;
}

const hist = (xs: number[]) => xs.reduce<Record<number, number>>((h, x) => ((h[x] = (h[x] ?? 0) + 1), h), {});

/** The tempo in BPM from the global step over one emulated second. */
async function measureBpm(rt: Rt, d: Device): Promise<number> {
  const s = rt.session;
  const at = anchor(d, 'cf.seq.value.step');
  await rt.ui.tap('PLAY', { until: { ms: 300, why: 'the sequencer runs' } });
  let steps = 0;
  let last = (await u32(s, at)) >>> 16;
  for (let t = 0; t < 1000; t += 5) {
    await rt.ui.wait({ ms: 5, why: 'sampling the global step' });
    const v = (await u32(s, at)) >>> 16;
    if (v !== last) steps += 1;
    last = v;
  }
  await rt.ui.tap('STOP', { until: { ms: 100, why: REDRAW } });
  await rt.ui.tap('STOP', { until: { ms: 100, why: REDRAW } });
  return steps * 15;
}

/** TEMPO, then encoder A up until the measured tempo is near `bpm`. */
async function setTempo(rt: Rt, d: Device, bpm: number): Promise<number> {
  let now = await measureBpm(rt, d);
  for (let round = 0; round < 16 && now < bpm - 20; round++) {
    await rt.ui.tap('TEMPO', { until: { ms: 300, why: REDRAW } });
    for (let i = 0; i < 48; i++) await rt.ui.turn('ENC A', 4, { until: { ms: 30, why: 'the gap between encoder events' } });
    await rt.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
    now = await measureBpm(rt, d);
    console.log(`DJS tempo now ${now}`);
  }
  return now;
}

function plan(rand: () => number, stepMs: number) {
  const ab = (n: number) => Array.from({ length: n }, (_, i) => (i % 2 === 0 ? 1 : 0));
  return {
    perStep: { slots: ab(16), gaps: Array(16).fill(Math.max(0, stepMs - 30)) },
    severalPerStep: { slots: ab(12), gaps: Array(12).fill(0) },
    randomPhase: { slots: ab(24), gaps: Array.from({ length: 24 }, () => Math.round(stepMs * (0.3 + 1.4 * rand()))) },
    sameAgain: { slots: [1, 1, 1, 0, 0, 1, 1], gaps: Array(7).fill(Math.round(stepMs * 0.7)) },
  };
}

cardRigs('direct-jump stress', { roots: JUMP, devices: ['dt2'] }, (h) => {
  test(
    'rapid A/B picks with DIRECT JUMP on: next step, continuous steps, the last pick wins',
    async () => {
      const rt = await h.first();
      const d = h.device;
      const s = rt.session;
      const p1 = await u32(s, anchor(d, 'cf.seq.value.pattern'));
      const p2 = p1 + 0x1db8c;
      await write(s, planSymbol(h.plan, 'dj_on'), '01');
      // pattern 2 is 12 steps long (pattern 1 keeps 16)
      await write(s, p2 + LEN, '000c');
      const perPattern = (p: number) => (p === p2 ? 12 : 16);
      const results: Result[] = [];
      for (const target of [120, 300]) {
        const bpm = target === 120 ? await measureBpm(rt, d) : await setTempo(rt, d, target);
        const stepMs = 15000 / bpm;
        const holdMs = target === 120 ? 20 : 8;
        const runs = plan(lcg(target), stepMs);
        // the tick interrupt's length while playing without picks, switch off and on (the baseline of the hooks' cost)
        for (const on of ['00', '01']) {
          await write(s, planSymbol(h.plan, 'dj_on'), on);
          results.push(await scenario(rt, d, `idle-${on === '01' ? 'on' : 'off'}@${bpm}`, { bpm, stepMs, holdMs, lengths: perPattern, globalLength: perPattern, slots: [], gaps: [] }));
        }
        for (const [name, run] of Object.entries(runs))
          results.push(await scenario(rt, d, `${name}@${bpm}`, { bpm, stepMs, holdMs, lengths: perPattern, globalLength: perPattern, ...run }));
      }
      const bpm = await measureBpm(rt, d);
      const stepMs = 15000 / bpm;
      const runs = plan(lcg(7), stepMs);
      // pattern 2 at 2x: every track goes on at the global step and no step is past the length (the stock track starts scale with the old speed)
      expect((await u32(s, p2 + SPEED)) >>> 24, 'the stock speed index is 1x').toBe(2);
      await write(s, p2 + SPEED, '00');
      for (const name of ['perStep', 'randomPhase'] as const)
        results.push(
          await scenario(rt, d, `speed-${name}@${bpm}`, {
            bpm,
            stepMs,
            holdMs: 8,
            lengths: perPattern,
            globalLength: perPattern,
            stepTicks: (p) => (p === p2 ? 3 : 6),
            ...runs[name],
          }),
        );
      // the stock change (switch off) for comparison: the same checks hold across the end of the pattern, the speed's late step included
      await write(s, planSymbol(h.plan, 'dj_on'), '00');
      results.push(
        await scenario(rt, d, `speed-stock@${bpm}`, {
          bpm,
          stepMs,
          holdMs: 8,
          lengths: perPattern,
          globalLength: perPattern,
          stepTicks: (p) => (p === p2 ? 3 : 6),
          stock: true,
          slots: [1],
          gaps: [17 * stepMs],
        }),
      );
      await write(s, planSymbol(h.plan, 'dj_on'), '01');
      await write(s, p2 + SPEED, '02');
      // PER TRACK: pattern 2 with track 1 five steps long, at the last tempo
      await write(s, p2 + MODE, '01');
      await write(s, p2 + TRACK_LEN, '0005');
      for (const name of ['perStep', 'randomPhase'] as const)
        results.push(
          await scenario(rt, d, `perTrack-${name}@${bpm}`, {
            bpm,
            stepMs,
            holdMs: 8,
            lengths: (p) => (p === p2 ? 5 : 16),
            perTrack: (p) => p === p2,
            globalLength: perPattern,
            ...runs[name],
          }),
        );
      await s.expectNoFault('rapid pattern picks');
      const worst = Math.max(...results.flatMap((r) => r.latency));
      console.log(`DJS worst latency ${worst} steps; ms ${JSON.stringify(results.map((r) => [r.name, r.maxLatencyMs]))}`);
      expect(results.flatMap((r) => r.breaks.map((b) => `${r.name}: ${b}`))).toEqual([]);
      expect(worst, 'every pick plays at the next step or, when it lands after that step boundary, the one after').toBeLessThanOrEqual(1);
    },
    1_800_000,
  );
});
