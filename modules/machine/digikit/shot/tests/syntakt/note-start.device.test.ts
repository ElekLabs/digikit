import fs from 'node:fs';
import path from 'node:path';
import { trackSetup, withViewObserver } from '@digi/dk-session';
import { deviceProfile, panelLedIndex } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { seedSettingsCard } from '@digi/regression/runtime/settings-record.ts';
import { storeSampleCard } from '../store-sample-card.ts';
import { initTrackSounds } from '@digi/regression/runtime/sound-init.ts';
import { storedKnobWord, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { parseFloatWav } from '@digi/signal';
import { MS, emulatorClock, pollUntil, repoRoot } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { PULSE, START_FRAMES, START_LEFT, startChannel, startMono } from '../shot-start.ts';
import { clickFrames } from '../shot-signals.ts';

// The start of a SHOT note on the Syntakt (finding 197): the stock amp spends the block of a start fading the old sound and opens in the next, so the peer voice host opens the new sound one block after the
// start bit, as the stock machines do. The sample is a train of 64-frame pulses, the first at file frame 0, so the capture shows where a note starts, how wide its first pulse is against the later ones and whether its first
// 32 frames fall. The track's machine type is chosen through the firmware's own machine commit (the debug module's SETUP command), as in peer-store-sample.device.test.ts.

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const samplePath = 'peer-fixture';
// A capture holds a whole note: its 24,000 frames, the tail the measurement reads after them and the start of the note.
const captureFrames = 62_400;
// Frames into the first note at which the retrigger key is pressed: between its pulses at 4800 and 9600.
const retriggerFrames = 7_200;
const SHOT_TRACK = 3;
// SHOT's default SMP word (shot_params.h): the note-on reads the sample index as frame word >> 8.
const shotDefaultSmp = Number(/#define\s+SHOT_D_SMP\s+(\w+)/.exec(
  fs.readFileSync(path.join(repoRoot(), 'modules/machine/digikit/shot/src/shot_params.h'), 'utf8'),
)![1]);

describeOn('st', 'SHOT note start on the Syntakt', () => {
  const device = 'st' as const;
  const profile = deviceProfile(device);
  {
    let dir: string | undefined;
    afterAll(() => {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
      handle.runtime.session.keepDiagnostics();
    });
    const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
    const shotPack = pack(shot);
    const debugPack = pack(debug);
    const handle = runtimeRig(device, 'SHOT with a store sample', {
      lifecycle: 'fresh',
      image: { kind: 'daemon' },
      fresh: true,
      // cold: reads the peer's memory (the stored sample's frames), which the link model does not keep
      dsp: 'cold',
      safety: { policy: 'off' },
      cards: { async cardImage() {
        const made = await storeSampleCard(device, { prefix: 'note-start', name: samplePath, wav: startMono(), shotPack, debugPack });
        dir = made.dir;
        const card = made.card;
        // The pool entry that SHOT's SMP default selects (entry 0) holds the store sample.
        seedSettingsCard(card, device, [[`${shot}/pool.0`, Buffer.from(samplePath).toString('hex')]]);
        return card;
      } },
    }).fresh();

    /** The PLAY key's LED: 1 while the transport is stopped. */
    const playLed = async () => {
      const at = 2 * panelLedIndex(device, 'PLAY');
      return Number.parseInt((await handle.runtime.session.leds()).leds.slice(at, at + 2), 16);
    };

    /** One note: the capture of `captureFrames` stereo frames from the press, ended on the PCM tap's own frame count. `again` presses the key a second time once the capture holds that many frames of the first note
     * (a retrigger), while it still plays. */
    async function playNote(name: string, track: number, again?: number) {
      const { session } = handle.runtime;
      const { client } = session;
      const wav = path.join(session.runDir, `${name}.wav`);
      // The clock runs free: a paused run that steps MAIN alone leaves the peer and the converter out of step.
      const missingBefore = (await session.status()).audio?.missing_blocks ?? 0;
      await client.call('pcm.tap', { action: 'start' });
      const frames = async () => (await client.call<{ samples: number }>('pcm.tap', { action: 'report' })).samples / 2;
      /** The capture holds `count` frames more than at `from`. */
      const captured = (from: number, count: number) => pollUntil(emulatorClock(session), frames, (now) => now >= from + count, { withinMs: 10_000, intervalMs: 5, message: `${name}: ${count} frames of PCM` });
      await client.call('pcm.tap', { action: 'capture', path: wav });
      try {
        const from = await frames();
        await client.inputTap(session.key(`TRIG ${track}`), (again === undefined ? 200 : 20) * MS);
        if (again !== undefined) {
          await captured(from, again);
          await client.inputTap(session.key(`TRIG ${track}`), 20 * MS);
        }
        await captured(from, (again ?? 0) + captureFrames);
      } finally {
        await client.call('pcm.tap', { action: 'capture_stop' });
      }
      const { audio } = await session.status();
      const missing = (audio?.missing_blocks ?? 0) - missingBefore;
      expect(missing, `${missing} audio blocks missing during ${name}: ${JSON.stringify(audio?.continuity)}`).toBe(0);
      const { samples, channels } = parseFloatWav(fs.readFileSync(wav));
      return { stereo: samples, channels };
    }

    /** The run-time machine type of SHOT, from the machines service's assignment while the modules commit, and the SETUP command of the debug module. */
    let shotType = 0;
    let setup: ReturnType<typeof trackSetup>;

    /** Choose SHOT on `track` (1 based) through the firmware's own machine commit; the call returns once the firmware has the type (SETUP_DONE, read back). */
    async function chooseShot(track: number) {
      await setup.setMachine(track - 1, shotType);
      // The firmware's default fill wrote SHOT's defaults into the track's sound object (the setter's own result). The audio-side block and the frame follow it
      // at the next trig, so the first note below is the proof that they did, and nothing waits on them here.
      const position = profile.modules!.knobs!.param_slots![0]!;
      const smp = await storedKnobWord(handle.runtime, device, track, position);
      expect(smp >> 8, `the sound object of track ${track} holds SHOT's default SMP word (0x${smp.toString(16)})`).toBe(shotDefaultSmp >> 8);
    }

    /** A note's start, from the left plane of a capture: the pulse train found from frame `from` on, and whether the right plane is the same. */
    function noteStart(note: Awaited<ReturnType<typeof playNote>>, from: number) {
      const st = note.stereo as Float32Array;
      const frames = Math.floor(st.length / note.channels);
      const l = Float32Array.from({ length: frames }, (_, i) => st[i * note.channels]!);
      const r = Float32Array.from({ length: frames }, (_, i) => st[i * note.channels + (note.channels > 1 ? 1 : 0)]!);
      const left = startChannel(l, START_LEFT, from);
      const right = startChannel(r, START_LEFT, from);
      let differ = 0;
      for (let i = left.origin; i < left.origin + START_FRAMES; i++) if (l[i] !== r[i]) differ++;
      return { l, left, right, differ };
    }

    // The filter is the stock one (finding 197) and starts from zero in the opening block: it may round the first edge, so the first pulse may be up to FILTER_FRAMES frames narrower or wider than a later one,
    // and the mean of its first four frames may sit below the plateau. Nothing else may: the pulse is the same in the following 60 frames.
    const FILTER_FRAMES = 3;
    function expectStartsInPlace(name: string, s: ReturnType<typeof noteStart>) {
      const { left, right } = s;
      const later = left.widths.slice(1);
      const text = `${name}: ${JSON.stringify(left)}`;
      expect(left.firstLate, `the first pulse sits at file frame 0; ${text}`).toBe(0);
      expect(left.starts.length, `${START_LEFT.length} pulses; ${text}`).toBe(START_LEFT.length);
      expect(later.every((w) => w === PULSE), `later pulses are ${PULSE} frames wide; ${text}`).toBe(true);
      expect(Math.abs(left.widths[0]! - PULSE), `the first pulse is as wide as a later one, within the filter's ${FILTER_FRAMES} frames; ${text}`).toBeLessThanOrEqual(FILTER_FRAMES);
      expect(left.level[0]!, `no fall: the first four frames are on their way up at most through the filter; ${text}`).toBeGreaterThan(0.5);
      for (let k = 1; k < left.level.length; k++) expect(Math.abs(left.level[k]! - 1), `no fall: frames ${4 * k} to ${4 * k + 3} are at the plateau; ${text}`).toBeLessThan(0.06);
      expect(right, `L equals R: the right plane is the left one; ${name}`).toEqual(left);
      expect(s.differ, `L equals R sample for sample; ${name}`).toBe(0);
    }

    test('the start of a note: first, repeat and retrigger open at file frame 0 with no fall, and the amp is in its declick state in the block of the start', async () => {
      const rt = handle.runtime;
      const { dk } = rt;
      await expectRuntimeBoot(rt);
      const events = await rt.listen({ fromBoot: true });
      const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
      shotType = assigned.args[1]!;
      setup = trackSetup(dk, events, {
        ready: { clock: rt.clock, withinMs: 30_000 },
        runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
      });
      // The peer audio path starts with the first transport run; its result is the POOL_LOAD.
      const { ui } = rt;
      await ui.tap('PLAY', { holdMs: 40, until: { state: playLed, done: (v) => v !== 1, what: 'PLAY lit' } });
      const load = await events.until('POOL_LOAD', undefined, { withinMs: 20_000 });
      await ui.tap('STOP', { holdMs: 40, until: { state: playLed, done: (v) => v === 1, what: 'PLAY dark' } });
      expect(load.args[1]! | 0).toBe(0);
      expect(load.args[2], 'published in full').toBe(START_FRAMES);
      await withViewObserver(dk, events, async (base, generation) => {
        await initTrackSounds(rt, device, viewWatch(dk, generation), base, [SHOT_TRACK]);
      });
      await chooseShot(SHOT_TRACK);
      const report: Record<string, unknown> = {};
      const dump = process.env.START_DUMP ?? handle.runtime.session.runDir;
      fs.mkdirSync(dump, { recursive: true });

      for (const name of ['first', 'repeat']) {
        const s = noteStart(await playNote(`start-${name}`, SHOT_TRACK), 0);
        report[name] = s.left;
        expectStartsInPlace(name, s);
      }

      // A retrigger while the first note plays: the second press falls between the pulses at 4800 and 9600 of the first note (100 to 200 ms after its start), so the capture holds seven pulses of
      // the first note and then the whole train of the second, which is measured from after the seventh.
      const played = await playNote('start-retrigger', SHOT_TRACK, retriggerFrames);
      const whole = noteStart(played, 0);
      let top = 0;
      for (const x of whole.l) top = Math.max(top, Math.abs(x));
      const seen = clickFrames(whole.l, top / 2, 64);
      expect(seen.length, `seven pulses of the first note, then ${START_LEFT.length} of the second; pulses at ${seen.join(',')}`).toBe(7 + START_LEFT.length);
      const retrigger = noteStart(played, seen[6]! + PULSE + 100);
      report.retrigger = retrigger.left;
      expectStartsInPlace('retrigger', retrigger);

      console.info('STARTREPORT', JSON.stringify(report));
      fs.writeFileSync(path.join(dump, 'note-start.json'), JSON.stringify(report));
      await handle.runtime.session.expectNoFault('note start');

      // The amp in the block of a start (finding 173: FUN_40001476 takes the start as its declick state 5 and opens in the next block). The run steps paused, 4000 base instructions at a time (a block of the peer is about 88,000),
      // and reads the amp's state, counter and level of the voice of the track (0x800049e0 + 0xc * voice) after each step, from the press until the state has left 5. The note is a second one: no capture is taken.
      const { client } = handle.runtime.session;
      const amp = 0x800049e0 + 0xc * (SHOT_TRACK - 1);
      const read = async () => {
        const hex = (await client.call<{ hex: string }>('mem.peer.peek', { addr: amp, len: 12 })).hex;
        return [0, 1, 2].map((i) => Number.parseInt(hex.slice(8 * i, 8 * i + 8), 16) >>> 0);
      };
      await client.call('run.mode', { mode: 'paused' });
      await client.inputTap(handle.runtime.session.key(`TRIG ${SHOT_TRACK}`), 3_000_000);
      const rows: { at: number; state: number; counter: number; level: number }[] = [];
      let left = false;
      for (let at = 0; at < 3000 && !left; at++) {
        await client.step(4000);
        const [state, counter, level] = await read();
        if (!rows.length || rows.at(-1)!.state !== state || rows.at(-1)!.counter !== counter || rows.at(-1)!.level !== level) rows.push({ at, state: state!, counter: counter!, level: level! });
        left = rows.some((r) => r.state === 5) && state !== 5;
      }
      const five = rows.filter((r) => r.state === 5);
      console.info('AMPB0', JSON.stringify({ rows: rows.slice(0, 60), levelQ31: five.map((r) => +(r.level | 0) / 2 ** 31) }));
      expect(five.length, `the amp is in state 5 in the block of a start; rows ${JSON.stringify(rows.slice(0, 40))}`).toBeGreaterThan(0);
    });
  }
});
