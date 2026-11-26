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

const stock = new Map<Device, Result>();

cardRigs('plock-class-step: the stock image (reference)', { roots: RT }, (h) => {
  test(
    'trig + FUNC + TUNE adds and clamps; the turn without a trig snaps to octaves',
    async () => {
      const r = await scenario(await h.first(), h.device);
      stock.set(h.device, r);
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
      const r = await scenario(await h.first(), h.device);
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
    },
    900_000,
  );
});
