import { emulatorSetHas, readTopMenuItems, readViewStack, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { expect } from 'vitest';
import { REDRAW } from '@digi/regression/runtime/panel-waits.ts';
import { devicesOf } from '@digi/regression/runtime/devices.ts';
import { patchkit } from '@digi/regression/runtime/patchkit.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { emulatedClockMs, pollEmulated } from '@digi/regression/runtime/waits.ts';
import { armTrace, readTrace } from '@digi/regression/runtime/pc-trace.ts';

/**
 * PROBE (lane led-probe, docs/findings view LED claim): a module view with an LedHandler part of our own lights NO through the firmware's LED walker.
 * The LEDs are read from the panel (`session.leds()`). The fixture `test/ui-views` carries the probe commands: [2, id, value], [3, can], [4] fault,
 * [5, declare]. LED ids are the firmware's (the byte of `leds.get` is at index id - 1 on DT2 and DN2).
 */
const REPORT = 0x0f;
const NO_ID = 14;
const WHITE = 0x71;
/** The LED walker (entry, its rts) per device, for the cost per frame. */
const WALKER: Record<string, [number, number]> = { dt2: [0x4011bd1e, 0x4011be0c], dn2: [0x4011d692, 0x4011d780], st: [0x40100a1a, 0x40100b08] };

type Leds = number[];
const read = async (rt: TestRuntime): Promise<Leds> => {
  const hex = (await rt.session.leds()).leds;
  return Array.from({ length: hex.length / 2 }, (_, i) => parseInt(hex.slice(2 * i, 2 * i + 2), 16));
};
/** The indices where `b` differs from `a`, as `index:from>to`. */
const diff = (a: Leds, b: Leds): string[] => b.flatMap((v, i) => (v === a[i] ? [] : [`${i}:${a[i]!.toString(16)}>${v.toString(16)}`]));
const nowMs = async (rt: TestRuntime) => emulatedClockMs(await rt.session.status());

async function expectViewLed(rt: TestRuntime): Promise<void> {
  const { session, dk } = rt;
  const device = session.options.device;
  const note = (what: string, value: unknown) => process.stdout.write(`LEDPROBE ${device} ${what}: ${JSON.stringify(value)}\n`);
  const tap = (key: string) => rt.ui.tap(key, { until: { ms: 300, why: REDRAW } });
  const leave = async () => {
    for (let i = 0; i < 4; i++) await tap('NO');
  };
  const send = async (...b: number[]) => expect((await dk.request(REPORT, Uint8Array.from(b))).status).toBe(0);
  const facts = viewStackFacts(device)!;
  const guest = emulatorRead(session);
  const depth = async () => (await readViewStack(guest, facts, 32)).length;
  /** LEDs after they stopped changing over 150 ms of emulated time. */
  const settled = async (): Promise<Leds> => {
    let last = '';
    let since = await nowMs(rt);
    const l = await pollEmulated(
      session,
      async () => ({ leds: await read(rt), at: await nowMs(rt) }),
      (s) => {
        const key = s.leds.join();
        if (key !== last) {
          last = key;
          since = s.at;
          return false;
        }
        return s.at - since >= 150;
      },
      { emulatedMs: 10_000, message: 'the LEDs did not settle' },
    );
    return l.leds;
  };

  await expectRuntimeReady(session, patchkit);
  await installWithDebug(rt, 'test/ui-views');
  await pollEmulated(session, depth, (n) => n > 0, { emulatedMs: 20_000, message: 'no main screen' });
  const events = await rt.listen();
  const opened = (flags: number) => events.until('VIEW_OPENED', (e) => (e.args[1]! | 0) === flags, { withinMs: 10_000 });
  const closed = () => events.until('VIEW_CLOSED', undefined, { withinMs: 10_000 });
  await leave();
  const main = await settled();
  const mainDepth = await depth();
  await tap('SETTINGS');
  const stockSettings = await settled();
  note('stock SETTINGS over main', diff(main, stockSettings));
  const items = await readTopMenuItems(guest, facts);
  await leave();
  const row = async (n: number) => {
    await tap('SETTINGS');
    for (let i = 0; i < items; i++) await tap('UP');
    for (let i = 0; i < n; i++) await tap('DOWN');
    await tap('YES');
  };
  const rowFull = items - 2;
  const NO = NO_ID - 1;

  // the ST's LED id to panel LED index is not known: sweep it
  if (device === 'st') {
    await row(rowFull + 1);
    await opened(1);
    await tap('NO');
    const seen: Record<number, string[]> = {};
    for (let id = 1; id <= 44; id++) {
      await send(2, id, WHITE);
      seen[id] = diff(main, await settled());
    }
    note('id sweep (id: changed panel LEDs against main)', seen);
    await send(2, NO_ID, WHITE);
    await send(1);
    await closed();
    await leave();
  }

  // overlay on the main screen
  await row(rowFull + 1);
  await opened(1);
  await tap('NO'); // the overlay takes no key: NO closes SETTINGS under it
  await pollEmulated(session, depth, (n) => n === mainDepth + 1, { emulatedMs: 10_000, message: 'the overlay is not alone over the main screen' });
  const lit = await settled();
  note('overlay over main', diff(main, lit));
  // a stock menu on top
  await tap('SETTINGS');
  const under = await settled();
  note('stock SETTINGS over our overlay, against stock SETTINGS', diff(stockSettings, under));
  await tap('NO');
  note('after the menu closed, against main', diff(main, await settled()));
  // can
  await send(3, 0);
  note('can = 0', diff(main, await settled()));
  await send(3, 1);
  note('can = 1', diff(main, await settled()));
  // negative control: another id lights another LED, and the assertion on NO sees it
  await send(2, 13, WHITE);
  const wrong = diff(main, await settled());
  note('wrong id 13', wrong);
  await send(2, NO_ID, WHITE);
  // cost of a frame
  const [from, to] = WALKER[device]!;
  const tcb = 0;
  const cost = async (what: string) => {
    await armTrace(session, { taskPtr: tcb, keep: 64, probes: [{ pc: from, label: 'in' }, { pc: to, label: 'out' }] });
    const start = await nowMs(rt);
    await pollEmulated(session, async () => (await nowMs(rt)) - start, (d) => d >= 500, { emulatedMs: 10_000, message: 'no time passed' });
    const { hits } = await readTrace(session, { allowTruncated: true });
    await session.client.pcProbeSet({ task_ptr: 0, keep: 0, probes: [] });
    const spans: number[] = [];
    let entry: number | null = null;
    for (const h of hits) {
      if (h.label === 'in') entry = h.icount;
      else if (entry !== null) {
        spans.push(h.icount - entry);
        entry = null;
      }
    }
    spans.sort((a, b) => a - b);
    note(`walker instructions per frame, ${what} (min, median, max, n)`, [spans[0], spans[spans.length >> 1], spans.at(-1), spans.length]);
  };
  await cost('overlay claiming');
  await send(3, 0);
  await cost('overlay, can = 0');
  await send(3, 1);
  await send(5, 0);
  note('view without the entry, against main', diff(main, await settled()));
  await cost('overlay without the entry');
  await send(5, 1);
  await settled();
  // close: how long until the LED is off
  const t0 = await nowMs(rt);
  await send(1);
  await closed();
  const t1 = await nowMs(rt);
  await pollEmulated(session, () => read(rt), (l) => diff(main, l).length === 0, { emulatedMs: 1_000, message: 'the LED stayed lit after close' });
  note('close: ms from the request to the LEDs as main', (await nowMs(rt)) - t0);
  note('close: ms from VIEW_CLOSED to the LEDs as main', (await nowMs(rt)) - t1);
  await cost('no module view');

  // full-screen view over SETTINGS
  await row(rowFull);
  await opened(0);
  const full = await settled();
  note('full view over SETTINGS, against stock SETTINGS', diff(stockSettings, full));
  note('full view, against main', diff(main, full));
  await tap('NO');
  await closed();
  const afterNo = await settled();
  note('after NO closed the full view, against stock SETTINGS', diff(stockSettings, afterNo));
  await leave();

  // unload while lit
  const path = moduleStorePath(device, 'test/ui-views');
  const openLit = async () => {
    await row(rowFull + 1);
    await opened(1);
    await tap('NO');
    return await settled();
  };
  note('lit before unload', diff(main, await openLit()));
  expect(await dk.unloadAndWait(path)).toEqual({ result: 0, unloaded: true });
  await closed();
  const gone = await settled();
  note('after unload while lit', diff(main, gone));
  await session.expectNoFault('unload with the LED lit');
  await leave();
  expect(await dk.loadAndWait(path)).toEqual({ result: 0, unloaded: false });
  // the assertions, before the fault: a fault stops the guest
  if (device !== 'st') {
    expect(diff(main, lit), 'only NO is lit, white').toEqual([`${NO}:${main[NO]!.toString(16)}>71`]);
    expect(diff(stockSettings, under), 'under a stock menu the LEDs are stock').toEqual([]);
    expect(wrong.some((d) => d.startsWith(`${NO}:`)), 'the negative control: id 13 does not light NO').toBe(false);
    expect(diff(main, gone), 'an unload leaves no light').toEqual([]);
  }

  // a fault in the owner's code while lit: no wait on the guest after it, it may have stopped
  note('lit before fault', diff(main, await openLit()));
  await send(4).catch((e: unknown) => note('the fault command', String(e)));
  // bounded reads of the status, not an emulated wait: the guest may not advance any more
  let cf = (await session.status()).cf;
  for (let i = 0; i < 500 && !cf.error; i++) cf = (await session.status()).cf;
  note('guest error after the fault', cf.error ?? null);
  note('after a fault in can', diff(main, await read(rt)));
}

runtimeTests('PROBE: a module view claims the NO LED', expectViewLed, {
  dsp: 'zero',
  devices: devicesOf((device) => emulatorSetHas(device, 'core/ui')),
});
