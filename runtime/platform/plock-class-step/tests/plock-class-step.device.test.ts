import { expect, test } from 'vitest';
import { encoder, type Device, type Session } from '@digi/test-support';
import { cardRigs, RT } from '@digi/regression/runtime/card-rig.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { bounded } from '@digi/regression/runtime/guest-access.ts';
import { REDRAW, SETTLE, type Rt } from '@digi/regression/runtime/panel-waits.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { panelKey } from '@digi/regression/runtime/project-kit.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';

/**
 * core/plock-class-step (cf.param.hook.lock_step): a p-lock turn with FUNC held uses the value class's step function, as the turn without a held trig does.
 * Device test because only the firmware shows it: the page turn, the encoder filter, the lock edit and the class step functions are firmware code. The same
 * gestures run on the image without the fix (the stock reference) and with it. Values are read where the firmware writes them, with PC probes: the lock edit's
 * store call (`cf.param.site.lock_delta.step_call` + 0xc: the stack holds obj, code, new value, step) and the plain setter (`cf.param.fn.set_value`: obj, code, value).
 */

const FIX = rootsOf('plock');
const FUNC_KEY = 'FUNC';
const TRIG = 'TRIG 1';
/** Bound of 4-detent encoder events per gesture: the stock filter swallows the first counts of an idle control (finding 03). */
const MAX_EVENTS = 24;
const ENCS = [...'ABCDEFGH'].map((c) => `ENC ${c}`);

const anchor = (d: Device, name: string) => portAnchorAddress(d, FIRMWARE[d], name);

async function u32(s: Session, addr: number): Promise<number> {
  const lo = (addr & ~3) >>> 0;
  const a = (await s.client.memPeek(lo))! >>> 0;
  if (lo === addr) return a;
  const b = (await s.client.memPeek(lo + 4))! >>> 0;
  const sh = (addr - lo) * 8;
  return ((a << sh) | (b >>> (32 - sh))) >>> 0;
}

async function cstr(s: Session, addr: number): Promise<string> {
  let out = '';
  for (let i = 0; i < 32; i += 4) {
    const w = await u32(s, addr + i);
    for (const sh of [24, 16, 8, 0]) {
      const c = (w >>> sh) & 0xff;
      if (c === 0) return out;
      out += String.fromCharCode(c);
    }
  }
  return out;
}

/** What the firmware knows of a code: its descriptor row (names, range, default) and its value class's step function (row + 0x40; 0 = none). */
async function codeInfo(s: Session, d: Device, code: number) {
  const row = anchor(d, 'cf.param.data.descriptor_table') + code * 60;
  // the value-class rows: the immediate of `addi.l #rows,d0` at +0x1e of the accessor (its count compare at +4 is under the runtime's hook)
  const vrow = (await u32(s, anchor(d, 'cf.param.fn.value_class') + 0x1e)) + code * 0x44;
  return {
    code,
    name: await cstr(s, await u32(s, row + 0x28)),
    short: await cstr(s, await u32(s, row + 0x30)),
    min: await u32(s, row + 8),
    max: await u32(s, row + 12),
    def: await u32(s, row + 16),
    step: (await u32(s, vrow + 0x3c)) === 0 ? 0 : await u32(s, vrow + 0x40),
  };
}
type CodeInfo = Awaited<ReturnType<typeof codeInfo>>;

/** The TUNE class: range 0x400..0x7c00, default 0x4000, with a step function (finding 160 section 3). */
const isTune = (c: CodeInfo) => c.min === 0x400 && c.max === 0x7c00 && c.def === 0x4000 && c.step !== 0;
/** A value on the octave grid of the TUNE step function: `(r + 0x40) << 8` with r a multiple of 12. */
const onOctave = (v: number) => (v & 0xff) === 0 && ((v >> 8) - 0x40) % 12 === 0;

interface Write {
  lock: boolean;
  code: number;
  value: number;
}

/** 4-detent events of `enc` in `dir`, 30 emulated ms apart, until the lock edit or the plain setter wrote once; the writes of the last event. */
async function turnUntilWrite(rt: Rt, d: Device, enc: string, dir: 1 | -1): Promise<Write[]> {
  const c = rt.session.client;
  await c.pcProbeClear();
  await c.pcProbeSet({
    keep: 16,
    probes: [
      { pc: anchor(d, 'cf.param.fn.set_value'), label: 'set', stack: 4 },
      { pc: anchor(d, 'cf.param.site.lock_delta.step_call') + 0xc, label: 'lock', stack: 3 },
    ],
  });
  const report = async () => (await c.pcProbeReport()).probes;
  for (let i = 0; i < MAX_EVENTS; i++) {
    await bounded(() => c.inputTurn(encoder(enc), 4 * dir));
    await rt.ui.wait({ ms: 30, why: 'the gap between encoder events (the stock encoder scales by event rate)' });
    if ((await report()).some((p) => p.count > 0)) break;
  }
  await rt.ui.wait({ ms: 100, why: SETTLE });
  const probes = await report();
  await c.pcProbeClear();
  const words = (label: string) => probes.find((p) => p.label === label)!.hits.map((h) => h.stack.map((x) => Number(x) >>> 0));
  return [
    ...words('lock').map((w) => ({ lock: true, code: w[1]!, value: w[2]! & 0xffff })),
    ...words('set').map((w) => ({ lock: false, code: w[2]!, value: w[3]! & 0xffff })),
  ];
}

/** One gesture (trig and FUNC held as asked); its first write. */
async function gesture(rt: Rt, d: Device, enc: string, dir: 1 | -1, { trig = false, func = false } = {}): Promise<Write> {
  if (trig) await panelKey(rt.session, TRIG, true);
  if (func) await panelKey(rt.session, FUNC_KEY, true);
  await rt.ui.wait({ ms: 100, why: SETTLE });
  if (func) {
    // the first event with FUNC held arms the page turn's FUNC lead-in (a count of 4 on the encoder's timer); it writes nothing
    await bounded(() => rt.session.client.inputTurn(encoder(enc), dir));
    await rt.ui.wait({ ms: 600, why: 'the FUNC lead-in of the encoder runs out' });
  }
  const writes = await turnUntilWrite(rt, d, enc, dir);
  if (func) await panelKey(rt.session, FUNC_KEY, false);
  if (trig) await panelKey(rt.session, TRIG, false);
  await rt.ui.wait({ ms: 200, why: SETTLE });
  console.log(`PCS ${d} gesture ${enc} trig=${trig} func=${func} writes ${JSON.stringify(writes)}`);
  expect(writes.length, `${enc} trig=${trig} func=${func}: a write`).toBeGreaterThan(0);
  return writes[0]!;
}

interface Result {
  tune: CodeInfo;
  other: CodeInfo;
  base: number;
  otherBase: number;
  lockFunc: Write;
  lockFine: Write;
  otherLockFunc: Write;
  plainFunc: Write;
  otherPlainFunc: Write;
}

/**
 * The scenario on one image. The knobs of the first page get a fine turn up each (their code and a start value off the stock default). Then step 1 gets a trig
 * (grid recording) and, with the trig held, FUNC + TUNE up, TUNE up without FUNC and FUNC + a second knob with a class step; then the same FUNC turns without a trig.
 */
async function scenario(rt: Rt, d: Device): Promise<Result> {
  await rt.ui.tap('SRC', { until: { ms: 300, why: REDRAW } });
  const knobs: { enc: string; info: CodeInfo; base: number }[] = [];
  for (const enc of ENCS) {
    const w = await turnUntilWrite(rt, d, enc, 1);
    if (w.length > 0) knobs.push({ enc, info: await codeInfo(rt.session, d, w[0]!.code), base: w[0]!.value });
  }
  console.log(`PCS ${d} page knobs ${JSON.stringify(knobs.map((k) => ({ enc: k.enc, ...k.info, step: k.info.step.toString(16), base: k.base })))}`);
  const tune = knobs.find((k) => isTune(k.info));
  if (tune) {
    TUNE_ENC.set(d, tune.enc);
    TUNE_INFO.set(d, tune.info);
  }
  // a knob whose class step moves it: a step function and a start value that is not its default
  const other = knobs.filter((k) => k !== tune && k.info.step !== 0 && k.base !== k.info.def).at(-1);
  expect(tune, 'a TUNE knob on the first page').toBeDefined();
  expect(other, 'a second knob with a class step on the first page').toBeDefined();
  await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
  await rt.ui.tap(TRIG, { until: { ms: 200, why: REDRAW } });
  const lockFunc = await gesture(rt, d, tune!.enc, 1, { trig: true, func: true });
  const lockFine = await gesture(rt, d, tune!.enc, 1, { trig: true });
  const otherLockFunc = await gesture(rt, d, other!.enc, 1, { trig: true, func: true });
  await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
  const plainFunc = await gesture(rt, d, tune!.enc, 1, { func: true });
  const otherPlainFunc = await gesture(rt, d, other!.enc, 1, { func: true });
  const r = { tune: tune!.info, other: other!.info, base: tune!.base, otherBase: other!.base, lockFunc, lockFine, otherLockFunc, plainFunc, otherPlainFunc };
  console.log(`PCS ${d} result ${JSON.stringify(r)}`);
  await rt.session.expectNoFault('p-lock gestures');
  expect([lockFunc, lockFine, otherLockFunc].every((w) => w.lock), 'the trig-held turns edit the lock').toBe(true);
  expect([plainFunc, otherPlainFunc].some((w) => w.lock), 'the turns without a trig write the sound').toBe(false);
  expect(onOctave(plainFunc.value), 'FUNC + TUNE without a trig: an octave').toBe(true);
  // the size of a fine move depends on the encoder's event rate (it accelerates); without FUNC the lock moves up and keeps a fine part (no snap)
  expect(lockFine.value > lockFunc.value && !onOctave(lockFine.value), 'TUNE without FUNC: fine steps up from the stored lock, not an octave').toBe(true);
  return r;
}

/** The TRK lock setter's store call (`cf.param.site.lock_set.range_call` + 0x38, `jsr (a0)` with a0 the plain setter): the stack holds obj, code, value, step. */
const TRK_STORE = 0x38;
/** Bound of 4-detent events of one sweep: ten octaves with the filter's first counts swallowed, and with the FUNC lead-in after each step (the stock
 * swallows the events of the next few encoder ticks, as without a trig). */
const SWEEP_EVENTS = 160;
/** Events past the first write at the range end that must not move the value. */
const PAST_END = 6;
/** Every fifth event of a sweep is a fast 16-detent turn (the stock encoder scales it up), so the ends also see a large delta. */
const BURST_EVERY = 5;

/**
 * Hold `hold` (TRK or the trig) and, if asked, FUNC; turn `enc` in `dir` one 4-detent event at a time (every BURST_EVERY-th a 16-detent one) until the value stayed at a range end for PAST_END
 * events (or SWEEP_EVENTS). The value each writing event stored, from the probe of that path: the TRK lock setter's store or the trig-held lock store.
 */
async function sweep(rt: Rt, d: Device, enc: string, dir: 1 | -1, hold: 'TRK' | 'TRIG', func: boolean, end: number, events = SWEEP_EVENTS): Promise<number[]> {
  const c = rt.session.client;
  const pc =
    hold === 'TRK' ? anchor(d, 'cf.param.site.lock_set.range_call') + TRK_STORE : anchor(d, 'cf.param.site.lock_delta.step_call') + 0xc;
  await panelKey(rt.session, hold === 'TRK' ? 'TRK' : TRIG, true);
  if (func) await panelKey(rt.session, FUNC_KEY, true);
  await rt.ui.wait({ ms: 100, why: SETTLE });
  const values: number[] = [];
  if (func) {
    // the lead-in event usually writes nothing; when the encoder filter lets it through, its write is the first of the sweep
    await c.pcProbeClear();
    await c.pcProbeSet({ keep: 16, probes: [{ pc, label: 'w', stack: 3 }] });
    await bounded(() => c.inputTurn(encoder(enc), dir));
    await rt.ui.wait({ ms: 600, why: 'the FUNC lead-in of the encoder runs out' });
    const lead = (await c.pcProbeReport()).probes[0]!.hits;
    if (lead.length > 0) values.push(Number(lead.at(-1)!.stack[2]) & 0xffff);
  }
  let atEnd = 0;
  for (let i = 0; i < events && atEnd < PAST_END; i++) {
    await c.pcProbeClear();
    await c.pcProbeSet({ keep: 16, probes: [{ pc, label: 'w', stack: 3 }] });
    await bounded(() => c.inputTurn(encoder(enc), (i % BURST_EVERY === BURST_EVERY - 1 ? 4 : 1) * 4 * dir));
    await rt.ui.wait({ ms: 60, why: 'the gap between encoder events (the stock encoder scales by event rate)' });
    const hits = (await c.pcProbeReport()).probes[0]!.hits;
    if (hits.length === 0) continue;
    const v = Number(hits.at(-1)!.stack[2]) & 0xffff;
    values.push(v);
    atEnd = v === end ? atEnd + 1 : 0;
  }
  await c.pcProbeClear();
  if (func) await panelKey(rt.session, FUNC_KEY, false);
  await panelKey(rt.session, hold === 'TRK' ? 'TRK' : TRIG, false);
  await rt.ui.wait({ ms: 200, why: SETTLE });
  console.log(`PCS ${d} sweep ${hold} func=${func} dir=${dir} values ${JSON.stringify(values)}`);
  return values;
}

/** The TRK and range-end gestures on the TUNE knob, after `scenario` left a trig on step 1 with a TUNE lock. */
async function ends(rt: Rt, d: Device, enc: string, tune: CodeInfo) {
  const trkDown = await sweep(rt, d, enc, -1, 'TRK', true, tune.min);
  const trkUp = await sweep(rt, d, enc, 1, 'TRK', true, tune.max);
  const trkFine = await sweep(rt, d, enc, -1, 'TRK', false, -1, 6);
  // a held trig edits its lock only in grid recording
  await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
  const trigDown = await sweep(rt, d, enc, -1, 'TRIG', true, tune.min);
  const trigUp = await sweep(rt, d, enc, 1, 'TRIG', true, tune.max);
  await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
  await rt.session.expectNoFault('TRK and range-end gestures');
  return { trkDown, trkUp, trkFine, trigDown, trigUp };
}

/** Encoder events of one burst and their gap: a fast turn sends events closer than the FUNC lead-in (4 ticks of the encoder's 10 ms timer). */
const BURST = 8;
const BURST_GAP_MS = 10;

/**
 * FUNC + `enc` with `hold` held (nothing, TRK or the trig): BURST one-detent events BURST_GAP_MS apart, then a pause. The count of class steps the path wrote
 * (writes of the TUNE code at that path's store). The stock re-arms the lead-in after each step of the turn without a trig, so a burst makes few steps; the
 * lock edits must make as many.
 */
async function burst(rt: Rt, d: Device, enc: string, dir: 1 | -1, hold: 'NONE' | 'TRK' | 'TRIG', code: number): Promise<number> {
  const c = rt.session.client;
  const probe =
    hold === 'TRK'
      ? { pc: anchor(d, 'cf.param.site.lock_set.range_call') + TRK_STORE, label: 'w', stack: 3, at: 1 }
      : hold === 'TRIG'
        ? { pc: anchor(d, 'cf.param.site.lock_delta.step_call') + 0xc, label: 'w', stack: 3, at: 1 }
        : { pc: anchor(d, 'cf.param.fn.set_value'), label: 'w', stack: 4, at: 2 };
  if (hold !== 'NONE') await panelKey(rt.session, hold === 'TRK' ? 'TRK' : TRIG, true);
  await panelKey(rt.session, FUNC_KEY, true);
  await rt.ui.wait({ ms: 100, why: SETTLE });
  await bounded(() => c.inputTurn(encoder(enc), dir));
  await rt.ui.wait({ ms: 600, why: 'the FUNC lead-in of the encoder runs out' });
  await c.pcProbeClear();
  await c.pcProbeSet({ keep: 64, probes: [{ pc: probe.pc, label: probe.label, stack: probe.stack }] });
  for (let i = 0; i < BURST; i++) {
    await bounded(() => c.inputTurn(encoder(enc), dir));
    await rt.ui.wait({ ms: BURST_GAP_MS, why: 'a fast turn: events closer than the lead-in' });
  }
  await rt.ui.wait({ ms: 300, why: SETTLE });
  const hits = (await c.pcProbeReport()).probes[0]!.hits.filter((h) => Number(h.stack[probe.at]) >>> 0 === code);
  await c.pcProbeClear();
  await panelKey(rt.session, FUNC_KEY, false);
  if (hold !== 'NONE') await panelKey(rt.session, hold === 'TRK' ? 'TRK' : TRIG, false);
  await rt.ui.wait({ ms: 200, why: SETTLE });
  console.log(`PCS ${d} burst ${hold} dir=${dir} steps ${hits.length}`);
  return hits.length;
}

/** Steps of an up and a down burst on each path (TRK edits every step: its count is per step 1, the stored lock's). */
async function bursts(rt: Rt, d: Device, enc: string, code: number) {
  const n = async (hold: 'NONE' | 'TRK' | 'TRIG') => (await burst(rt, d, enc, 1, hold, code)) + (await burst(rt, d, enc, -1, hold, code));
  const plain = await n('NONE');
  await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
  const trig = await n('TRIG');
  await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
  return { plain, trig };
}

/** One octave per writing event in `dir`, then the range end held: every value on the octave grid and in range, each move 12 semitones. */
function expectOctaveSweep(values: number[], dir: 1 | -1, tune: CodeInfo, what: string) {
  const why = `${what}: ${JSON.stringify(values)}`;
  expect(values.length, `${why}: writes`).toBeGreaterThan(PAST_END);
  expect(values.every((v) => v >= tune.min && v <= tune.max), `${why}: every stored value in range (no ERR)`).toBe(true);
  expect(values.every(onOctave), `${why}: every value an octave`).toBe(true);
  expect(values.at(-1), `${why}: stops at the range end`).toBe(dir < 0 ? tune.min : tune.max);
  for (let i = 1; i < values.length; i++) {
    const step = values[i]! - values[i - 1]!;
    expect(step === 0 || step === dir * 12 * 256, `${why}: event ${i} moves one octave or stays at the end`).toBe(true);
  }
}


/** A value on the semitone grid of TUNE: a multiple of 256. */
const onSemi = (v: number) => (v & 0xff) === 0;

/** One semitone per writing event in `dir` (from an off-grid start the nearer semitone that way), then the range end held: every value in range and on the
 * semitone grid, each move one semitone. */
function expectSemiSweep(values: number[], start: number, dir: 1 | -1, tune: CodeInfo, what: string, end?: number) {
  const why = `${what}: ${JSON.stringify(values)}`;
  expect(values.length, `${why}: writes`).toBeGreaterThan(2);
  expect(values.every((v) => v >= tune.min && v <= tune.max && onSemi(v)), `${why}: every value a semitone in range`).toBe(true);
  const first = dir > 0 ? (start & ~0xff) + 0x100 : ((start + 0xff) & ~0xff) - 0x100;
  expect(values[0], `${why}: the first move from ${start} is to the next semitone`).toBe(first);
  for (let i = 1; i < values.length; i++) {
    const step = values[i]! - values[i - 1]!;
    expect(step === dir * 256 || (step === 0 && values[i] === end), `${why}: event ${i} moves one semitone or stays at the end`).toBe(true);
  }
  if (end !== undefined) expect(values.at(-1), `${why}: stops at the range end`).toBe(end);
}

/** The stock encoder decoder (`cf.input.fn.enc_decoder`, DT2 0x4011e598): `move.l (clock).l,d0` at +0x38 (the clock's address at +0x3a) and the drop path
 * `clr.l (a2)` at +0x46, taken while `clock - push_time < 0x28`. An unpushed encoder's push time is 0 and the clock wraps every 0x1000 ticks, so every
 * turn in the 0x28 ticks after a wrap is dropped, with the counts still pending (finding 58). Stock code on every image. */
const DEC_CLOCK = 0x3a;
const DEC_DROP = 0x46;
const WRAP = 0x1000;

/** The emulated instruction count and the decoder's clock, read one after the other; and the instructions of one clock tick. */
async function decoderClock(s: Session, d: Device) {
  const addr = await u32(s, anchor(d, 'cf.input.fn.enc_decoder') + DEC_CLOCK);
  const read = async () => ({ at: Number((await s.client.status()).elapsed), clock: (await u32(s, addr)) & 0xfff });
  return { addr, read };
}

/**
 * Trig (with `trig`; grid recording) and FUNC held on the TUNE knob, the lead-in run out: one 4-detent event at a time, 700 ms apart, `n` events,
 * the first half up, the rest down. Each event: the writes it made (the lock store, or without the trig the plain setter) and whether the decoder
 * dropped it. With `inWindow` the events instead land 12 ticks after
 * a clock wrap (scheduled by instruction count), inside the decoder's dead window.
 */
async function detents(rt: Rt, d: Device, enc: string, n: number, { inWindow = false, trig = true } = {}) {
  const c = rt.session.client;
  const clock = await decoderClock(rt.session, d);
  const t0 = await clock.read();
  await rt.ui.wait({ ms: 300, why: 'the decoder clock moves' });
  const t1 = await clock.read();
  const ticks = (t1.clock - t0.clock + WRAP) % WRAP;
  expect(ticks, 'the decoder clock runs').toBeGreaterThan(0);
  const perTick = (t1.at - t0.at) / ticks;
  const store = trig ? anchor(d, 'cf.param.site.lock_delta.step_call') + 0xc : anchor(d, 'cf.param.fn.set_value');
  if (trig) await panelKey(rt.session, TRIG, true);
  await panelKey(rt.session, FUNC_KEY, true);
  await rt.ui.wait({ ms: 100, why: SETTLE });
  await bounded(() => c.inputTurn(encoder(enc), 1));
  await rt.ui.wait({ ms: 600, why: 'the FUNC lead-in of the encoder runs out' });
  const out: { writes: number; dropped: boolean }[] = [];
  for (let i = 0; i < n; i++) {
    await c.pcProbeClear();
    await c.pcProbeSet({ keep: 16, probes: [{ pc: store, label: 'w', stack: 3 }, { pc: anchor(d, 'cf.input.fn.enc_decoder') + DEC_DROP, label: 'drop', stack: 0 }] });
    const dir = i < n / 2 ? 1 : -1; // half up, half down: one detent at a time in one direction
    if (inWindow) {
      const now = await clock.read();
      const at = Math.round(now.at + (WRAP - now.clock + 12) * perTick);
      await c.inputTurn(encoder(enc), 4 * dir, at);
      await rt.ui.wait({ ms: Math.ceil((at - now.at) / 132_000) + 400, why: 'the scheduled event and its write' });
    } else {
      await bounded(() => c.inputTurn(encoder(enc), 4 * dir));
      await rt.ui.wait({ ms: 700, why: 'one detent at a time: past the FUNC lead-in' });
    }
    const probes = (await c.pcProbeReport()).probes;
    out.push({ writes: probes.find((p) => p.label === 'w')!.count, dropped: probes.find((p) => p.label === 'drop')!.count > 0 });
  }
  await c.pcProbeClear();
  await panelKey(rt.session, FUNC_KEY, false);
  if (trig) await panelKey(rt.session, TRIG, false);
  await rt.ui.wait({ ms: 200, why: SETTLE });
  console.log(`PCS ${d} detents trig=${trig} window=${inWindow} ${JSON.stringify(out)}`);
  return out;
}

const stock = new Map<Device, Result>();
const TUNE_ENC = new Map<Device, string>();
const TUNE_INFO = new Map<Device, CodeInfo>();

cardRigs('plock-class-step: the stock image (reference)', { roots: RT }, (h) => {
  test(
    'trig + FUNC + TUNE adds and clamps; the turn without a trig snaps to octaves',
    async () => {
      const rt = await h.first();
      const r = await scenario(rt, h.device);
      stock.set(h.device, r);
      const e = await ends(rt, h.device, TUNE_ENC.get(h.device)!, r.tune);
      expect(e.trkDown.every(onOctave), 'TRK + FUNC + TUNE: the stock lock setter adds the coarse delta (no octave steps)').toBe(false);
      expect(onOctave(r.lockFunc.value), 'FUNC + TUNE with a trig: no octave (the stock gap)').toBe(false);
      expect(r.otherLockFunc.value, `${r.other.short}: the stock lock edit ignores the class step`).not.toBe(r.otherPlainFunc.value);
      // the decoder's dead window after its clock wraps is stock: FUNC + TUNE without a trig, an event 12 ticks after the wrap, is dropped and writes nothing
      const w = await detents(rt, h.device, TUNE_ENC.get(h.device)!, 2, { inWindow: true, trig: false });
      expect(w.every((e) => e.dropped && e.writes === 0), `stock: a turn in the window is dropped ${JSON.stringify(w)}`).toBe(true);
    },
    900_000,
  );
});

cardRigs('plock-class-step', { roots: FIX }, (h) => {
  test(
    'trig + FUNC + TUNE lands on the octave the turn without a trig gives; without FUNC a fine step; without the trig stock',
    async () => {
      const rt = await h.first();
      const r = await scenario(rt, h.device);
      const ref = stock.get(h.device);
      expect(ref, 'the stock reference ran first').toBeDefined();
      expect(onOctave(r.lockFunc.value), 'the lock lands on an octave').toBe(true);
      expect(r.lockFunc.value, 'the octave the turn without a trig gives from the same value').toBe(r.plainFunc.value);
      expect(r.otherLockFunc.value, `${r.other.short}: the lock edit follows the class step as the turn without a trig does`).toBe(r.otherPlainFunc.value);
      // without the trig: the same writes as on the stock image
      expect({ base: r.base, otherBase: r.otherBase, plainFunc: r.plainFunc, otherPlainFunc: r.otherPlainFunc }).toEqual({
        base: ref!.base,
        otherBase: ref!.otherBase,
        plainFunc: ref!.plainFunc,
        otherPlainFunc: ref!.otherPlainFunc,
      });
      const e = await ends(rt, h.device, TUNE_ENC.get(h.device)!, r.tune);
      expectOctaveSweep(e.trkDown, -1, r.tune, 'TRK + FUNC + TUNE down');
      expectOctaveSweep(e.trkUp, 1, r.tune, 'TRK + FUNC + TUNE up');
      expectOctaveSweep(e.trigDown, -1, r.tune, 'trig + FUNC + TUNE down');
      expectOctaveSweep(e.trigUp, 1, r.tune, 'trig + FUNC + TUNE up');
      // without FUNC the TRK edit keeps the stock add: from the top a fine step down (less than an octave, off the grid)
      // a fast turn: the lock edit makes as many steps as the turn without a trig (the stock lead-in after each step), not one per event
      const b = await bursts(rt, h.device, TUNE_ENC.get(h.device)!, r.tune.code);
      expect(b.plain, `a burst without a trig steps at least once each way ${JSON.stringify(b)}`).toBeGreaterThanOrEqual(2);
      expect(b.plain, `the burst is faster than the lead-in ${JSON.stringify(b)}`).toBeLessThan(2 * BURST);
      expect(b.trig, `trig + FUNC + TUNE: the steps of the turn without a trig ${JSON.stringify(b)}`).toBe(b.plain);
      const fine = e.trkFine[0]!;
      expect(fine < r.tune.max && fine > r.tune.max - 12 * 256 && !onOctave(fine), `TRK + TUNE without FUNC: a fine step ${JSON.stringify(e.trkFine)}`).toBe(true);
    },
    900_000,
  );

  test(
    'one detent at a time writes the lock as often as the stock turn (the encoder filter and the decoder window drop the same); TUNE SNAP SEMI steps semitones',
    async () => {
      const rt = await h.first();
      const d = h.device;
      const alone = !TUNE_ENC.has(d);
      if (alone) {
        // run by itself (-t): find the TUNE knob of the first SRC page and put a trig on step 1, as the first test does
        await rt.ui.tap('SRC', { until: { ms: 300, why: REDRAW } });
        for (const e of ENCS) {
          const w = await turnUntilWrite(rt, d, e, 1);
          const info = w.length > 0 ? await codeInfo(rt.session, d, w[0]!.code) : undefined;
          if (info && isTune(info)) {
            TUNE_ENC.set(d, e);
            TUNE_INFO.set(d, info);
            break;
          }
        }
      }
      const enc = TUNE_ENC.get(d);
      expect(enc, 'the TUNE knob').toBeDefined();
      // the first test left the SRC page open (a second SRC press would show its other page) and a trig with a TUNE lock on step 1; grid recording on
      await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
      if (alone) await rt.ui.tap(TRIG, { until: { ms: 200, why: REDRAW } });
      const tune = TUNE_INFO.get(d)!;
      // the "missed lock": trig + FUNC + TUNE one detent at a time against FUNC + TUNE without a trig (the stock path), the same events: the stock
      // encoder filter swallows some of them on both (it keeps counts back after a rest); the lock edit must write on as many as the stock turn
      await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
      const plainSlow = await detents(rt, d, enc!, 24, { trig: false });
      await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
      const slow = await detents(rt, d, enc!, 24);
      const slow2 = await detents(rt, d, enc!, 24);
      await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
      const plainSlow2 = await detents(rt, d, enc!, 24, { trig: false });
      await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
      // events that reached the page: they wrote, or the decoder dropped them (its window, which the page never sees)
      const reached = (x: { writes: number; dropped: boolean }[]) => x.filter((e) => e.writes > 0 || e.dropped).length;
      const show = (x: { writes: number; dropped: boolean }[]) => x.map((e) => (e.dropped ? 'D' : String(e.writes))).join('');
      const whySlow = JSON.stringify({ trig: [show(slow), show(slow2)], plain: [show(plainSlow), show(plainSlow2)] });
      expect([...slow, ...slow2].every((e) => e.writes <= 1), `one write an event at most ${whySlow}`).toBe(true);
      expect(reached(slow) + reached(slow2), `the lock edit writes on as many events as the stock turn without a trig ${whySlow}`).toBeGreaterThanOrEqual(
        reached(plainSlow) + reached(plainSlow2) - 2,
      );
      expect(reached(slow) + reached(slow2), `the lock edit writes ${whySlow}`).toBeGreaterThan(0);
      const win = await detents(rt, d, enc!, 2, { inWindow: true });
      expect(win.every((e) => e.dropped && e.writes === 0), `a detent in the window is dropped before the page sees it ${JSON.stringify(win)}`).toBe(true);
      // TUNE SNAP SEMI (the switch the DIGIKIT menu sets): the lock edits step by whole semitones; the turn without a trig stays the octave snap
      const semi = planSymbol(h.plan, 'plock_tune_semi');
      await rt.session.client.call('mem.cf.write', { addr: semi, hex: '01' });
      // a fine trig edit first leaves the lock between two semitones; then trig + FUNC down and up, one semitone a writing event
      // (up, or down when the lock is at the top: the gestures before may leave it at either end)
      let trigFine = await sweep(rt, d, enc!, 1, 'TRIG', false, -1, 8);
      if (onSemi(trigFine.at(-1) ?? 0)) trigFine = await sweep(rt, d, enc!, -1, 'TRIG', false, -1, 8);
      const start = trigFine.at(-1)!;
      expect(onSemi(start), `TUNE without FUNC leaves a fine value ${JSON.stringify(trigFine)}`).toBe(false);
      const trigDown = await sweep(rt, d, enc!, -1, 'TRIG', true, -1, 40);
      expectSemiSweep(trigDown, start, -1, tune, 'SEMI trig + FUNC + TUNE down', trigDown.includes(tune.min) ? tune.min : undefined);
      const trigUp = await sweep(rt, d, enc!, 1, 'TRIG', true, -1, 40);
      expectSemiSweep(trigUp, trigDown.at(-1)!, 1, tune, 'SEMI trig + FUNC + TUNE up', trigUp.includes(tune.max) ? tune.max : undefined);
      // TRK + FUNC (every step's lock): semitones too
      const trkUp = await sweep(rt, d, enc!, 1, 'TRK', true, -1, 40);
      const whyTrk = JSON.stringify(trkUp);
      expect(trkUp.length, `SEMI TRK + FUNC + TUNE writes ${whyTrk}`).toBeGreaterThan(2);
      expect(trkUp.every((v) => onSemi(v) && v >= tune.min && v <= tune.max), `SEMI TRK: every value a semitone ${whyTrk}`).toBe(true);
      for (let i = 1; i < trkUp.length; i++) expect([0, 256], `SEMI TRK: one semitone an event ${whyTrk}`).toContain(trkUp[i]! - trkUp[i - 1]!);
      await rt.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
      const plain = await gesture(rt, d, enc!, 1, { func: true });
      expect(onOctave(plain.value) && !plain.lock, `FUNC + TUNE without a trig: still an octave at SEMI ${JSON.stringify(plain)}`).toBe(true);
      await rt.session.client.call('mem.cf.write', { addr: semi, hex: '00' });
      await rt.session.expectNoFault('detents and SEMI');
    },
    900_000,
  );
});
