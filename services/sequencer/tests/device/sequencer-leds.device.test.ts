import { pollUntil, word } from '@digi/test-support';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { panelLedIndex, portAnchorAddress, portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { selectTrackFreeAt } from '@digi/regression/runtime/pattern-flags.ts';
import { LOCK_DATA } from '@digi/regression/runtime/pattern-locks.ts';
import { setTrackLengths } from '@digi/regression/runtime/sequencer-song.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/**
 * What only the panel shows: a programmed trig that the track's step mask rests shows the sequencer service's look on its trig key, in grid recording, and the module's unload gives the stock
 * value back (finding 205, docs/plans/sequencer-change.md 12.5). The fixture `test/sequencer-mask` owns every voice track. It publishes the mask of pass 0 at once: it rests steps 5, 9 and 13, and
 * the mask of each pass after (published as each pass begins, as a generator module does) rests 5 and 13. Pass 0 is the first pass of every start: the firmware's counter starts over at PLAY and at
 * CONTINUE. So the transport read is a firmware fact too: a stopped transport shows the first mask, a playing one the pass the counter stands at (the paused state, from MIDI stop, is not reachable by a key and is a host test). Trigs sit on keys 1, 5, 9 and 13 of the
 * selected track (grid recording: RECORD, then the keys); the LEDs are read from the panel (`session.leds()`), by the LED index of the key in the device's key table. Values read from the panel: 0x11 a
 * trig that plays, 0x1a the resting look, 0x71 the playhead (the step playing now), 0x01 off; the Syntakt's palette gives the same readings for its values 3 and 4 (finding 205 section 2a). Waits end
 * on the LED state asked for or on the step counter's wrap.
 */
const SERVICE_SITE = 'cf.sequencer.site.grid_trig_led';
const FIXTURE = 'test/sequencer-mask';
const PASSES = 'cf.sequencer.value.pass_counter'; // u32[tracks], the pass counter of each track (all tracks have the same length here)
const KEYS = [1, 5, 9, 13];
/** Rested by every pass, and the keys the first pass of a start rests as well. */
const RESTED = [5, 13];
const FIRST_RESTED = [5, 9, 13];
const PLAYS = 0x11;
const REST = 0x1a;
const PLAYHEAD = 0x71;
const OFF = 0x01;
/** The lock count of (track, step), from the pattern's start (the lock data at LOCK_DATA and its count table 0x5510 on DT2 1.17, 0x56f0 on DN2 1.12; finding 205 section 5b): a byte at + track * 0x80 + step. */
const LOCK_COUNT_AT: Partial<Record<string, number>> = { dt2: LOCK_DATA + 0x5510, dn2: LOCK_DATA + 0x56f0 };
const WITHIN = { withinMs: 60_000, intervalMs: 20 } as const;

cardRigs('sequencer: the trig keys of rested steps', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SERVICE_SITE)), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('a rested trig that carries a lock shows the resting look, and a lock without a trig keeps the stock look', async () => {
    const rt: TestRuntime = await h.load('sequencer-leds-locks', { modules: [FIXTURE], selection: [moduleStorePath(h.device, FIXTURE)] });
    expect((await bootInfo(rt.session, h.plan)).results.slice(0, 1), 'the fixture loads').toEqual([0]);
    const led = (name: string) => panelLedIndex(h.device, name);
    const key = async (k: number): Promise<number> => parseInt((await rt.session.leds()).leds.slice(2 * led(`TRIG ${k}`), 2 * led(`TRIG ${k}`) + 2), 16);
    const byteAt = async (addr: number): Promise<number> => ((await word(rt.session, addr - (addr % 4))) >>> ((3 - (addr % 4)) * 8)) & 0xff;
    const at = (name: string) => portAnchorAddress(h.device, FIRMWARE[h.device], name);
    // The trig bit the service reads, from the firmware's own memory: bit 0 of the step's flag word at the start of the track's record. The selected track is the one whose bit changed at both steps when the trigs
    // were placed (a device's default pattern can hold trigs on other tracks).
    const pattern = await word(rt.session, at('cf.sequencer.value.pattern_ptr'));
    const recordSize = at('cf.sequencer.value.track_record_size');
    const flag = async (track: number, step: number) => (await byteAt(pattern + track * recordSize + 2 * step + 1)) & 1;
    const bits = async () => Promise.all(Array.from({ length: 16 }, async (_, t) => [await flag(t, 0), await flag(t, 4), await flag(t, 12)]));
    // the steps the test places trigs on are free on the track it selects (the Syntakt's first track holds trigs of its own)
    await selectTrackFreeAt(rt, h.device, [0, 4, 12]);
    const before = await bits();
    // Stopped, so the keys show the first mask: it rests steps 4, 8 and 12 (keys 5, 9 and 13). Trigs on keys 1 and 5; key 13 will carry a lock and no trig.
    await rt.ui.tap('RECORD', { until: { state: async () => parseInt((await rt.session.leds()).leds.slice(2 * led('RECORD'), 2 * led('RECORD') + 2), 16), done: (v) => v !== OFF, what: 'RECORD lit' } });
    await rt.ui.tap('TRIG 1', { until: { state: () => key(1), done: (v) => v === PLAYS, what: 'TRIG 1 lit' } });
    await rt.ui.tap('TRIG 5', { until: { state: () => key(5), done: (v) => v === REST, what: 'TRIG 5 lit as rested' } });
    const after = await bits();
    const tracks = after.flatMap((now, t) => (before[t]![0] === 0 && now[0] === 1 && before[t]![1] === 0 && now[1] === 1 && now[2] === 0 ? [t] : []));
    expect(tracks.length, 'the trigs of steps 0 and 4 set bit 0 of the flag word at the start of one track record, and no other').toBe(1);
    const track = tracks[0]!;
    // A lock of any parameter is the count byte of (track, step) in the pattern's lock data (finding 205 section 5b); the user's hold and turn writes nothing here, so the byte is written.
    const lockCount = LOCK_COUNT_AT[h.device];
    if (lockCount === undefined) {
      record(h.artifacts, 'sequencer-leds-locks', { device: h.device, locks: 'not driven: the lock count of this device is not found' });
      return;
    }
    const lock = (step: number, count: number) => rpc(rt.session, 'mem.cf.write', { addr: pattern + lockCount + track * 0x80 + step, hex: count.toString(16).padStart(2, '0') });
    await lock(4, 1);
    await lock(12, 1);
    // layer 3 now: the lone lock lights its key with the stock value; the rested trig with its lock shows the resting look; the trig that plays is untouched
    await pollUntil(rt.clock, () => key(13), (v) => v === PLAYS, { ...WITHIN, message: 'the key of the lone lock did not light' });
    const shown = { rested: await key(5), lone: await key(13), plays: await key(1) };
    console.info(`sequencer-leds-locks ${h.device} track ${track} ${JSON.stringify(shown)}`);
    record(h.artifacts, 'sequencer-leds-locks', { device: h.device, track, ...shown });
    expect(shown, 'a rested trig with a lock rests, a lone lock is stock, a playing trig is stock').toEqual({ rested: REST, lone: PLAYS, plays: PLAYS });
    await lock(4, 0);
    await lock(12, 0);
    await rt.session.expectNoFault('the trig LED hook');
  });

  test('the keys show the first pass before and after every start, the passes after the first while playing, and the unload gives the stock value back', async () => {
    const rt: TestRuntime = await h.load('sequencer-leds', { modules: [FIXTURE], selection: [moduleStorePath(h.device, FIXTURE)] });
    const loaded = await bootInfo(rt.session, h.plan);
    expect(loaded.results.slice(0, 1), 'the fixture loads').toEqual([0]);
    const leds = Object.fromEntries(KEYS.map((k) => [k, panelLedIndex(h.device, `TRIG ${k}`)]));
    const ledValue = async (index: number): Promise<number> => parseInt((await rt.session.leds()).leds.slice(2 * index, 2 * index + 2), 16);
    const recordLed = panelLedIndex(h.device, 'RECORD');
    const playLed = panelLedIndex(h.device, 'PLAY');
    const read = async (): Promise<Record<number, number>> => {
      const hex = (await rt.session.leds()).leds;
      return Object.fromEntries(KEYS.map((k) => [k, parseInt(hex.slice(2 * leds[k]!, 2 * leds[k]! + 2), 16)]));
    };
    // what each key shows when the pass is the first of a start, and when it is one after: the playhead may stand on any key
    const look = (rested: number[]): Record<number, number> => Object.fromEntries(KEYS.map((k) => [k, rested.includes(k) ? REST : PLAYS]));
    const FIRST = look(FIRST_RESTED);
    const LATER = look(RESTED);
    const matches = (want: Record<number, number>, now: Record<number, number>) => KEYS.every((k) => now[k] === want[k] || now[k] === PLAYHEAD);
    const shows = (want: Record<number, number>) => async () => matches(want, await read());
    const passAt = portAnchorAddress(h.device, FIRMWARE[h.device], PASSES);
    // The hook reads the pass counter of the selected track, and the tracks need not wrap in the same tick. The sample is pass 0 for every track when all the counters read 0, and a later pass
    // for every track when all read 2 or more: the selected track is then in the pass whatever it is.
    const TRACKS_SEEN = 12;
    const passes = async (): Promise<{ low: number; high: number }> => {
      const all = await Promise.all(Array.from({ length: TRACKS_SEEN }, (_, t) => word(rt.session, passAt + 4 * t)));
      return { low: Math.min(...all), high: Math.max(...all) };
    };
    await selectTrackFreeAt(rt, h.device, KEYS.map((k) => k - 1));
    // one bar a pass on every track: the Syntakt's tracks have lengths of their own, up to 64 steps, and this test waits for passes of all of them
    await setTrackLengths(rt, h.device, TRACKS_SEEN, 16);
    // grid recording: the trigs go on; the mask of pass 0 is held already, so the keys show it before any play
    await rt.ui.tap('RECORD', { until: { state: () => ledValue(recordLed), done: (v) => v !== OFF, what: 'RECORD lit' } });
    for (const k of KEYS) {
      await rt.ui.tap(`TRIG ${k}`, { until: { state: async () => (await read())[k]!, done: (v) => v === FIRST[k], what: `TRIG ${k} lit as the first pass shows it` } });
    }
    const before = await read();
    expect(before, 'before the first play: the keys show pass 0').toEqual(FIRST);

    /**
     * PLAY, then the keys sampled with the pass counter read on both sides of each sample (a sample counts only when the counter did not move): `during` is what the keys showed in pass 0 (the counter starts
     * over at PLAY), `after` what they showed from pass 2 on. Ends when the counter, seen at 0 since the PLAY, reaches `passes`. A sample taken before the counter is zeroed shows the stopped or the old pass: it is not pass 0.
     */
    const play = async (passes_: number) => {
      await rt.ui.tap('PLAY', { until: { state: () => ledValue(playLed), done: (v) => v !== OFF, what: 'PLAY lit' } });
      const during: Record<number, Set<number>> = Object.fromEntries(KEYS.map((k) => [k, new Set<number>()]));
      const after: Record<number, Set<number>> = Object.fromEntries(KEYS.map((k) => [k, new Set<number>()]));
      let sawZero = false;
      await pollUntil(
        rt.clock,
        async () => {
          const earlier = await passes();
          const now = await read();
          const later = await passes();
          if (earlier.low !== later.low || earlier.high !== later.high) return -1;
          if (later.high === 0) {
            sawZero = true;
            for (const k of KEYS) during[k]!.add(now[k]!);
          }
          if (sawZero && later.low >= 2) for (const k of KEYS) after[k]!.add(now[k]!);
          return sawZero ? later.low : -1;
        },
        (n) => n >= passes_,
        { ...WITHIN, message: `the pass counters did not all reach ${passes_}` },
      );
      return { during, after };
    };
    const only = (seen: Record<number, Set<number>>, want: Record<number, number>) => KEYS.every((k) => [...seen[k]!].every((v) => v === want[k] || v === PLAYHEAD));

    // PLAY from the stop: the first pass is shaped as pass 0, the passes after as the masks published for them
    const first = await play(4);
    record(h.artifacts, 'sequencer-leds', { device: h.device, before, firstPass: Object.fromEntries(KEYS.map((k) => [k, [...first.during[k]!].map((v) => v.toString(16))])), later: Object.fromEntries(KEYS.map((k) => [k, [...first.after[k]!].map((v) => v.toString(16))])) });
    const dump = (seen: Record<number, Set<number>>) => JSON.stringify(Object.fromEntries(KEYS.map((k) => [k, [...seen[k]!].map((v) => v.toString(16))])));
    console.info(`sequencer-leds ${h.device} before ${JSON.stringify(before)} firstPass ${dump(first.during)} later ${dump(first.after)}`);
    expect(only(first.during, FIRST), `the first pass after PLAY shows the first mask: ${dump(first.during)}`).toBe(true);
    expect(only(first.after, LATER), 'the later passes show the masks published for them (key 9 plays)').toBe(true);

    // STOP stops (both play words read 0 after one STOP on the panel; the paused state 2 comes from MIDI stop, not from a key): the counter stands at its pass, and the keys show the first mask, which the next PLAY plays
    await rt.ui.tap('STOP', { until: { state: () => ledValue(playLed), done: (v) => v === OFF, what: 'PLAY dark after STOP' } });
    await pollUntil(rt.clock, shows(FIRST), (ok) => ok, { ...WITHIN, message: 'the stopped transport did not show the first mask on the keys' });
    const restarted = await play(2);
    expect(only(restarted.during, FIRST), 'the first pass after STOP and PLAY shows the first mask').toBe(true);
    await rt.ui.tap('STOP', { until: { state: () => ledValue(playLed), done: (v) => v === OFF, what: 'PLAY dark after the second STOP' } });
    await pollUntil(rt.clock, shows(FIRST), (ok) => ok, { ...WITHIN, message: 'the keys did not show the first mask when stopped again' });

    // the unload gives all four back
    expect(await h.usb(rt, (dk) => dk.unloadAndWait(moduleStorePath(h.device, FIXTURE))), 'the fixture unloads while stopped').toEqual({ result: 0, unloaded: true });
    await pollUntil(rt.clock, shows(look([])), (ok) => ok, { ...WITHIN, message: 'the four trig keys did not return to the stock value after the unload' });
    await rt.session.expectNoFault('the trig LED hook');
  });
});
