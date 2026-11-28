import { expect, test } from 'vitest';
import type { Device, Session } from '@digi/test-support';
import { cardRigs, type CardRig } from '@digi/regression/runtime/card-rig.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { cardStore, portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { encodeSettings } from '@digi/regression/runtime/project-kit.ts';
import { openDigikitMenu } from '@digi/regression/runtime/flows/menu.ts';
import { REDRAW, type Rt } from '@digi/regression/runtime/panel-waits.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';

/**
 * core/direct-jump (cf.seq.hook.change_test, start_load, reseat_tail): a pattern picked while the sequencer plays. Device test because only the firmware
 * shows it: the tick interrupt, the request ring and the change are firmware code. The sequencer state is read where the firmware keeps it (the playing
 * pattern, the global step, the track steps; finding 161), sampled every 10 emulated ms while it plays (a step is 125 ms at the default 120 BPM).
 * With the switch off the change is the stock one: at the end of the pattern, from step 0. With it on: on the next step, at the step that follows; the
 * trig reads of track 1 (`cf.seq.fn.step_trig`, probed) go from the old pattern's step to the new pattern's next step. A PER TRACK pattern (set by writing
 * its mode and track 1's length) puts track 1 at its old next step modulo its own length.
 */

const JUMP = rootsOf('jump');
const SAMPLE_MS = 10;

const anchor = (d: Device, name: string) => portAnchorAddress(d, FIRMWARE[d], name);

async function u32(s: Session, addr: number): Promise<number> {
  const lo = (addr & ~3) >>> 0;
  const a = (await s.client.memPeek(lo))! >>> 0;
  if (lo === addr) return a;
  const b = (await s.client.memPeek(lo + 4))! >>> 0;
  const sh = (addr - lo) * 8;
  return ((a << sh) | (b >>> (32 - sh))) >>> 0;
}

interface Sample {
  ms: number;
  pattern: number;
  step: number;
  track: number;
}

async function sample(rt: Rt, d: Device, ms: number): Promise<Sample> {
  const s = rt.session;
  return {
    ms,
    pattern: await u32(s, anchor(d, 'cf.seq.value.pattern')),
    step: (await u32(s, anchor(d, 'cf.seq.value.step'))) >>> 16,
    track: (await u32(s, anchor(d, 'cf.seq.value.track_step'))) >>> 24,
  };
}

/** Sample until `done` (or `withinMs` emulated ms); every sample. */
async function watch(rt: Rt, d: Device, withinMs: number, done: (x: Sample) => boolean): Promise<Sample[]> {
  const out: Sample[] = [];
  for (let ms = 0; ms <= withinMs; ms += SAMPLE_MS) {
    const x = await sample(rt, d, ms);
    out.push(x);
    if (done(x)) break;
    await rt.ui.wait({ ms: SAMPLE_MS, why: 'the sequencer steps (125 ms a step)' });
  }
  return out;
}

interface Change {
  /** The last sample on the old pattern and the first on the new one. */
  before: Sample;
  after: Sample;
  /** Emulated ms from the pick to the change. */
  ms: number;
  /** The first trig read of track 1 from the new pattern. */
  firstRead: { pattern: number; step: number } | undefined;
  /** The last trig read of track 1 from the old pattern. */
  lastOld: { pattern: number; step: number } | undefined;
}

/**
 * PLAY, wait until the global step reaches `at`, pick pattern 2 (PTN, TRIG 2), watch the change, STOP and pick pattern 1 again (stopped: at once).
 * `on` sets the switch through its control word.
 */
async function pickWhilePlaying(h: CardRig, rt: Rt, on: boolean | null, at: number): Promise<Change> {
  const d = h.device;
  const s = rt.session;
  if (on !== null) {
    const ctl = planSymbol(h.plan, 'dj_on');
    await s.client.call('mem.cf.write', { addr: ctl, hex: on ? '01' : '00' });
  }
  const first = (await sample(rt, d, 0)).pattern;
  await rt.ui.tap('PLAY', { until: { ms: 50, why: REDRAW } });
  await watch(rt, d, 4000, (x) => x.step === at);
  // the trig reads of track 1 from just before the pick on: (pattern, step) of each, in order
  await s.client.pcProbeClear();
  await s.client.pcProbeSet({ keep: 128, probes: [{ pc: anchor(d, 'cf.seq.fn.step_trig'), label: 'trig', stack: 5 }] });
  await rt.ui.tap('PTN', { until: { ms: 30, why: REDRAW } });
  await rt.ui.tap('TRIG 2', { until: { ms: 1, why: 'the pick is queued by the key press' } });
  const seen = await watch(rt, d, 4000, (x) => x.pattern !== first);
  await rt.ui.wait({ ms: 300, why: 'two more steps of trig reads' });
  const reads = (await s.client.pcProbeReport()).probes[0]!.hits
    .map((x) => x.stack.map((v) => Number(v) >>> 0))
    .filter((w) => w[1] === 0)
    .map((w) => ({ pattern: w[2]!, step: w[4]! }));
  await s.client.pcProbeClear();
  await rt.ui.tap('STOP', { until: { ms: 100, why: REDRAW } });
  await rt.ui.tap('STOP', { until: { ms: 100, why: REDRAW } });
  await rt.ui.tap('PTN', { until: { ms: 30, why: REDRAW } });
  await rt.ui.tap('TRIG 1', { until: { ms: 200, why: REDRAW } });
  const i = seen.findIndex((x) => x.pattern !== first);
  expect(i, `pattern 2 played: ${JSON.stringify(seen.slice(-3))}`).toBeGreaterThan(0);
  const next = seen[i]!.pattern;
  const c = {
    before: seen[i - 1]!,
    after: seen[i]!,
    ms: seen[i]!.ms,
    firstRead: reads.find((r) => r.pattern === next),
    lastOld: reads.filter((r) => r.pattern === first).at(-1),
  };
  console.log(`DJ ${d} on=${on} at=${at} ${JSON.stringify(c)}`);
  expect((await sample(rt, d, 0)).pattern, 'pattern 1 again after the stop').toBe(first);
  return c;
}

// the toggle's key is written to settings copy B (copy A holds the seeded record)
cardRigs('direct-jump', { roots: JUMP, devices: ['dt2'], storeExtra: [cardStore('dt2').setB] }, (h) => {
  test(
    'off: the change waits for the end of the pattern and starts at step 0; on: the next step, at the same position',
    async () => {
      const rt = await h.first();
      // the switch is off at boot (bss): the stock change
      const off = await pickWhilePlaying(h, rt, null, 4);
      expect(off.after.step, 'off: the new pattern starts at step 0').toBe(0);
      expect(off.before.step, 'off: the old pattern played to its last step').toBe(15);
      expect(off.after.track, 'off: track 1 starts at step 0').toBe(0);

      const on = await pickWhilePlaying(h, rt, true, 4);
      expect(on.ms, 'on: the change comes at the next step boundary after the pick').toBeLessThan(125 + 30);
      expect(on.after.step, 'on: the new pattern goes on from the next step').toBe((on.before.step + 1) % 16);
      expect(on.after.step, 'on: not the start of the pattern').not.toBe(0);
      expect(on.after.track, 'on: track 1 goes on at the same step').toBe(on.after.step);
      expect(on.lastOld?.step, 'on: the old pattern played up to the step before').toBe(on.before.step);
      expect(on.firstRead, 'on: the next trigs come from the new pattern at the next step').toEqual({ pattern: on.after.pattern, step: on.after.step });

      // off again: stock
      const back = await pickWhilePlaying(h, rt, false, 6);
      expect(back.after.step, 'off again: step 0').toBe(0);
      expect(back.before.step, 'off again: the end of the pattern').toBe(15);
      // PER TRACK: pattern 2 with track 1 five steps long; it goes on at its old next step modulo 5
      const p2 = on.after.pattern;
      const track = p2 + 0x48c;
      console.log(`DJ dt2 pattern 2 mode ${(await u32(rt.session, p2 + 0x1db79)) >>> 24} track 1 length ${(await u32(rt.session, track)) >>> 16} speed ${(await u32(rt.session, p2 + 0x48f)) >>> 24} pattern speed ${(await u32(rt.session, p2 + 0x1db7a)) >>> 24}`);
      await rt.session.client.call('mem.cf.write', { addr: p2 + 0x1db79, hex: '01' });
      await rt.session.client.call('mem.cf.write', { addr: track, hex: '0005' });
      const per = await pickWhilePlaying(h, rt, true, 7);
      expect(per.ms, 'per track: the change comes within two steps of the pick').toBeLessThan(2 * 125 + 30);
      expect(per.after.track, 'per track: track 1 at its old next step modulo its length 5').toBe(per.after.step % 5);
      expect(per.firstRead, 'per track: the next trigs of track 1 come from that step').toEqual({ pattern: p2, step: per.after.track });
      await rt.session.expectNoFault('pattern changes while playing');
    },
    900_000,
  );

  test(
    'DIGIKIT > DIRECT JUMP: the saved key turns the switch on at the boot, YES turns it off and on',
    async () => {
      const read = async (rt: Rt) => (await u32(rt.session, planSymbol(h.plan, 'dj_on'))) >>> 24;
      // settings copy A holds seq/direct_jump = 1 (the record the menu writes)
      const saved = encodeSettings(1, [['seq/direct_jump', Buffer.from([1])]]);
      const sector = Buffer.concat([saved, Buffer.alloc(512 - (saved.length % 512 || 512))]);
      const rt = await h.load('saved-on', { selection: [], foreign: { [cardStore(h.device).setA]: sector } });
      expect(await read(rt), 'the saved key: the switch is on after the boot (the boot builds the SETTINGS list)').toBe(1);
      await openDigikitMenu(rt);
      // ABOUT, HEALTH, MEMORY, MODULES, DIRECT JUMP
      for (let i = 0; i < 4; i++) await rt.ui.tap('DOWN', { until: { drained: true } });
      await rt.ui.tap('YES', { until: { state: () => read(rt), done: (v) => v === 0, what: 'the switch off after YES on DIRECT JUMP' } });
      await rt.ui.tap('YES', { until: { state: () => read(rt), done: (v) => v === 1, what: 'the switch on after a second YES' } });
      await rt.ui.wait({ ms: 2500, why: 'the settings record is written 2 s after the change' });
      await rt.session.expectNoFault('DIRECT JUMP toggled');
    },
    900_000,
  );
});
