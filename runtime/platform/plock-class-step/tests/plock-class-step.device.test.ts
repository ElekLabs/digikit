import { expect, test } from 'vitest';
import { encoder, type Device, type Session } from '@digi/test-support';
import { cardRigs, RT } from '@digi/regression/runtime/card-rig.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { bounded } from '@digi/regression/runtime/guest-access.ts';
import { REDRAW, SETTLE, type Rt } from '@digi/regression/runtime/panel-waits.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { panelKey } from '@digi/regression/runtime/project-kit.ts';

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
  if (tune) TUNE_ENC.set(d, tune.enc);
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
  if (func) {
    await bounded(() => c.inputTurn(encoder(enc), dir));
    await rt.ui.wait({ ms: 600, why: 'the FUNC lead-in of the encoder runs out' });
  }
  const values: number[] = [];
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

const stock = new Map<Device, Result>();
const TUNE_ENC = new Map<Device, string>();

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
});
