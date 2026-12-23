import fs from 'node:fs';
import path from 'node:path';
import { SetupRefused, trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { storeSampleCard } from '../store-sample-card.ts';
import { initTrackSounds } from '@digi/regression/runtime/sound-init.ts';
import { landOnPage, peerKnobWord, soundWord, storedKnobWord, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { parseFloatWav, rms, windowRms } from '@digi/signal';
import { measure } from '../../../../../../packages/sharc-rig-kit/src/pcmpin.ts';
import { MS, emulatorClock, scheduledTurns, repoRoot, waitClock, word } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "SHOT's peer voice plays a store sample on the real peer CPU image, chosen through the firmware's own machine commit on two tracks, and the stock TUNE knob folds into its pitch",
  devices: { where: 'capabilities.dsp', is: 'peer' },
  modules: ['digikit/shot', 'core/services/machines', 'core/services/samples', 'digikit/debug'],
  patchModules: ['core/peer-audio', 'core/health', 'core/input', 'core/card-guard', 'core/rows'],
  incidental: [{ module: 'digikit/debug', reason: 'reports module load status' }],
  plusdrive: true,
  dksampleWasm: true,
});

// SHOT plays a sample of the digikit store on the Syntakt: the samples service publishes the pool entry to the peer, SHOT's voice renders it,
// and the stock TUNE knob of the track (knob position 0) folds into the pitch like on a stock machine. SHOT is a machine type of the kit like a stock one: the
// debug module's SETUP command chooses it on a track through the firmware's own machine commit (the call the machine list makes), with no menu steps, and the peer
// plays the voice of the machine type each track's frame carries.

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const samplePath = 'peer-fixture';
const sampleHz = 440;
const noteMs = 450;
const SHOT_TRACK = 3;
const SECOND_TRACK = 5;
// Track 9 (index 8) is the first analog track: a run-time type is offered on the digital tracks 1 to 8 only.
const ANALOG_TRACK = 9;
// SHOT's default SMP word (shot_params.h): the note-on reads the sample index as frame word >> 8.
const shotDefaultSmp = Number(/#define\s+SHOT_D_SMP\s+(\w+)/.exec(
  fs.readFileSync(path.join(repoRoot(), 'modules/machine/digikit/shot/src/shot_params.h'), 'utf8'),
)![1]);
const tap = { holdMs: 40, until: { drained: true } } as const;

describeOn('st', 'SHOT with a digikit store sample on the Syntakt', () => {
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
        const made = await storeSampleCard(device, { prefix: 'peer-store-sample', name: samplePath, shotPack, debugPack });
        dir = made.dir;
        const card = made.card;
        // The pool entry that SHOT's SMP default selects (entry 0) holds the store sample.
        seedSettingsCard(card, device, [[`${shot}/pool.0`, Buffer.from(samplePath).toString('hex')]]);
        return card;
      } },
    }).fresh();

    /** TUNE of the voice that plays `track`: knob position 0 of MAIN's copy of the MAIN-to-peer frame (finding 164: voice v plays track v + 1). */
    const tuneWord = (track: number) => peerKnobWord(handle.runtime, device, track, 0);

    const expectedHz = (tune: number) => sampleHz * 2 ** ((tune - profile.adapter!.peer_audio!.tune_center) / (256 * 12));

    /** The peer host's view of `track` while a note plays: the frame type byte (peer copy and MAIN's), the installed types, the track's bound slot, the voice, the pool. */
    async function peerDiag(track: number) {
      const { session } = handle.runtime;
      const pa = profile.adapter!.peer_audio!;
      const peek = async (addr: number, len: number) =>
        Buffer.from((await session.client.call<{ hex: string }>('mem.peer.peek', { addr, len })).hex, 'hex');
      // layout of PeerAudioState (frame.h): voices at 20, bound[] at 64, voice[] at 72, types at 168 (104 bytes each: active, kit, disabled, silent ...), pool at 584
      const base = pa.state_base;
      const host = await peek(base + 20, 564);
      const u32 = (b: Buffer, at: number) => b.readUInt32BE(at);
      const types = [0, 1, 2, 3].map((i) => `{active ${u32(host, 148 + 104 * i)} kit ${u32(host, 148 + 104 * i + 4)} silent ${u32(host, 148 + 104 * i + 12)} voices ${u32(host, 148 + 104 * i + 32)}}`);
      const bound = [...host.subarray(44, 52)].join(',');
      const v = 52 + 12 * (track - 1);
      const voice = `running ${u32(host, v)} gate ${u32(host, v + 4)} block ${u32(host, v + 8)}`;
      const pool = await peek(base + 584, 140 + 24 * 2);
      const entries = [0, 1].map((i) => [0, 1, 2, 3, 4, 5].map((k) => u32(pool, 140 + 24 * i + 4 * k)).join('/'));
      const peerFrame = await peek(0x80008000, 0x14 * 8);
      const mainWord0 = await word(session, pa.main_frame + 0x14 * (track - 1));
      const lane = (b: Buffer, t: number) => b.readUInt16BE(0x14 * t).toString(16);
      const words = [...Array(10).keys()].map((k) => peerFrame.readUInt16BE(0x14 * (track - 1) + 2 * k).toString(16)).join(' ');
      const stored = (await Promise.all([...Array(8).keys()].map((k) => storedKnobWord(handle.runtime, device, track, k)))).map((w) => w.toString(16)).join(' ');
      return `frame words [${words}] stored positions 0..7 [${stored}] peerFrame voice${track - 1} word0 0x${lane(peerFrame, track - 1)} main word0 0x${(mainWord0 >>> 16).toString(16)} installed ${types.join(' ')} bound ${bound} voice ${voice} pool entries state/start/frames/written/rate/epoch ${entries.join(' | ')} pool used/pending/releasing ${u32(pool, 0)}/${u32(pool, 4)}/${u32(pool, 8)} MAIN type ${shotType}`;
    }

    async function playNote(name: string, track: number) {
      const { session } = handle.runtime;
      const { client } = session;
      await waitClock(emulatorClock(session), 800); // the tail of an earlier note ends
      const wav = path.join(session.runDir, `${name}.wav`);
      // The clock runs free: a paused run that steps MAIN alone leaves the peer and the converter out of step.
      let diag = '';
      const missingBefore = (await session.status()).audio?.missing_blocks ?? 0;
      await client.call('pcm.tap', { action: 'capture', path: wav });
      try {
        await client.inputTap(session.key(`TRIG ${track}`), 200 * MS);
        await waitClock(emulatorClock(session), 120);
        diag = await peerDiag(track);
        await waitClock(emulatorClock(session), noteMs - 120);
      } finally {
        await client.call('pcm.tap', { action: 'capture_stop' });
      }
      const { audio } = await session.status();
      const missing = (audio?.missing_blocks ?? 0) - missingBefore;
      expect(missing, `${missing} audio blocks missing during ${name}: ${JSON.stringify(audio?.continuity)}`).toBe(0);
      const { samples, rate, channels } = parseFloatWav(fs.readFileSync(wav));
      const { fp } = measure(samples, { rate, channels, windowFrames: 4096 });
      const mono = Array.from({ length: Math.floor(samples.length / channels) }, (_, i) => samples[i * channels]!);
      return { hz: fp.periodic?.pitch.hz ?? 0, peakDb: fp.peak_db, onset: fp.onset, wav, diag, mono, rate };
    }

    const cents = (hz: number, expected: number) => 1200 * Math.log2(hz / expected);
    let stock: Awaited<ReturnType<typeof playNote>>;
    let events: RuntimeEvents;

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

    /** One note of SHOT on `track` at the pitch of its TUNE word: a periodic signal, audible, with an onset, and no audio block missing. */
    async function expectShotNote(name: string, track: number) {
      const note = await playNote(name, track);
      const tune = await tuneWord(track);
      console.log(`LEVEL ${name} peak ${note.peakDb.toFixed(2)} dBFS`);
      const text = `${JSON.stringify({ ...note, mono: undefined })} TUNE 0x${tune.toString(16)} expects ${expectedHz(tune).toFixed(2)} Hz; ${note.diag}`;
      expect(note.hz, `a periodic signal is captured; ${text}`).toBeGreaterThan(20);
      // The stock gain, filter and amp stages run on the voice (finding 196); the host gives the gain stage the knob top as level, so the lane passes at unity: the floor is the one of the lane before the stages ran.
      expect(note.peakDb, `level; ${text}`).toBeGreaterThan(-40);
      expect(note.onset, `an onset; ${text}`).toBeGreaterThanOrEqual(0);
      expect(Math.abs(cents(note.hz, expectedHz(tune))), `pitch within 5 cents; ${text}`).toBeLessThan(5);
      await handle.runtime.session.expectNoFault(`SHOT on track ${track}`);
    }

    test('track 3 plays the store sample through SHOT at the pitch of its TUNE word', async () => {
      const rt = handle.runtime;
      const { dk, ui } = rt;
      await expectRuntimeBoot(rt);
      events = await rt.listen({ fromBoot: true });
      // The machines service assigns the type while the modules commit, before the first POOL_LOAD: events.until drops what it skips, so this wait comes first.
      const assigned = await events.until(
        'MACHINE_TYPE_ASSIGNED',
        (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'),
        { withinMs: 1000 },
      );
      shotType = assigned.args[1]!;
      expect(shotType, 'the run-time range of the device').toBeGreaterThanOrEqual(dynamicRange(device)[0]);
      // SETUP is refused until the debug module's track watch has its baseline. The device's stock ids run above the first id of the other devices' run-time range, so the first run-time type is its own.
      setup = trackSetup(dk, events, {
        ready: { clock: rt.clock, withinMs: 30_000 },
        runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
      });
      // The peer audio path starts with the first transport run.
      await ui.tap('TRIG 1', tap);
      await ui.tap('PLAY', tap);
      await ui.tap('STOP', tap);
      // The samples service publishes the pool entry to the peer's SampleStore and logs the result.
      const load = await events.until('POOL_LOAD', undefined, { withinMs: 20_000 });
      expect(load.args[1]! | 0, 'the peer acknowledged the publication').toBe(0);
      expect(load.args[2], 'the sample was published in full').toBe(4_800);
      // A known starting sound on the tracks that play SHOT: the factory project's sounds carry random LFOs on machine knobs (track 3: LFO1 on the SMP word, track 5: LFO2 on
      // the third knob), which move the SMP index of the voice every ~250 ms. INIT TRACK SOUND (manual 8.6.8) clears them (after the POOL_LOAD wait: events.until drops the events it skips); the machine change below then sets SHOT's defaults.
      await withViewObserver(dk, events, async (base, generation) => {
        await initTrackSounds(rt, device, viewWatch(dk, generation), base, [SHOT_TRACK, SECOND_TRACK]);
      });
      // The stock sound of track 1, before SHOT is chosen anywhere.
      stock = await playNote('stock-before', 1);
      expect(stock.peakDb, 'stock track 1 sounds').toBeGreaterThan(-55);

      await chooseShot(SHOT_TRACK);
      await expectShotNote('shot-track3', SHOT_TRACK);
    });

    test('SHOT on a second track plays at its own TUNE word while track 3 keeps playing', async () => {
      await chooseShot(SECOND_TRACK);
      await expectShotNote('shot-track5', SECOND_TRACK);
      await expectShotNote('shot-track3-again', SHOT_TRACK);
    });

    test('SHOT is refused on the analog track 9 and its machine type stays', async () => {
      // SHOT's default fill writes its SMP word into the sound object (chooseShot); an unchanged word shows the commit did not run
      const typeAt = (track: number) => storedKnobWord(handle.runtime, device, track, profile.modules!.knobs!.param_slots![0]!);
      const before = await typeAt(ANALOG_TRACK);
      const refused = await setup.setMachine(ANALOG_TRACK - 1, shotType).then(
        () => undefined,
        (e: unknown) => e,
      );
      expect(refused, 'the machine permit refuses a run-time type on an analog track').toBeInstanceOf(SetupRefused);
      expect((refused as SetupRefused).status, 'the firmware kept the old type').toBe(-53);
      expect(await typeAt(ANALOG_TRACK), 'the sound object of track 9 is unchanged').toBe(before);
      await handle.runtime.session.expectNoFault('SHOT refused on track 9');
    });

    test('the stock TUNE knob of track 3 moves the pitch of SHOT', async () => {
      const rt = handle.runtime;
      const { session, ui } = rt;
      const before = await tuneWord(SHOT_TRACK);
      const storedBefore = await storedKnobWord(rt, device, SHOT_TRACK, 0);
      await ui.tap(`TRIG ${SHOT_TRACK}`, { until: { drained: true } });
      await withViewObserver(rt.dk, events, async (base, generation) => {
        await landOnPage(rt, viewWatch(rt.dk, generation), 'SYN', base);
      });
      // The panel wire (finding 70): the first encoder message after a page change only shows the value, and the stock encoder accelerates by event rate, so one
      // message of a few detents moves nothing: send one message, then a fast burst (the scratch runs: the burst of ten moved TUNE 0x4002 -> 0x42da).
      const turns = scheduledTurns(session, rt.clock);
      await turns.burst('ENC A', 1);
      await turns.burst('ENC A', 10, 4, 20);
      await pollEmulated(session, () => storedKnobWord(rt, device, SHOT_TRACK, 0), (n) => n !== storedBefore, {
        emulatedMs: 3000, message: 'the stored TUNE word of track 3 follows ENC A',
      });
      // The audio-side block reloads from the sound object at the trig and the frame word glides to it: the note plays first and the frame word is read where the note
      // held it (TUNE of the voice, as the pitch folds it).
      const note = await playNote('shot-tuned', SHOT_TRACK);
      const after = await tuneWord(SHOT_TRACK);
      expect(after, `the TUNE frame word of track 3 left its old value 0x${before.toString(16)}`).not.toBe(before);
      const text = `${JSON.stringify({ ...note, mono: undefined })} TUNE 0x${before.toString(16)} -> 0x${after.toString(16)} expects ${expectedHz(after).toFixed(2)} Hz`;
      expect(Math.abs(cents(note.hz, expectedHz(after))), `pitch within 5 cents; ${text}`).toBeLessThan(5);
      await session.expectNoFault('TUNE of track 3');
    });

    /** The captured note as numbers: the RMS of 20 ms windows from the onset, the peak window, and the time the window RMS stays at or above 10 % of the peak. */
    function envelope(note: Awaited<ReturnType<typeof playNote>>) {
      const win = Math.round(note.rate * 0.02);
      const levels = windowRms(note.mono.slice(Math.max(0, note.onset)), win);
      const top = Math.max(...levels);
      const last = levels.findLastIndex((l) => l >= top * 0.1);
      return { peak: +top.toFixed(5), lengthMs: Math.round(((last + 1) * win * 1000) / note.rate), total: +rms(note.mono.slice(Math.max(0, note.onset))).toFixed(5) };
    }

    /**
     * Turn an encoder of the page that is shown, in fast bursts (the stock encoder accelerates by event rate), until the stored word of the track's sound object is at or
     * below `target`. The first message after a page change only shows the value (finding 70).
     */
    async function turnDownTo(track: number, enc: string, index: number, target: number) {
      const turns = scheduledTurns(handle.runtime.session, handle.runtime.clock);
      await turns.burst(`ENC ${enc}`, 1);
      const trace = [await soundWord(handle.runtime, device, track, index)];
      for (let n = 0; n < 24 && trace.at(-1)! > target; n++) {
        await turns.burst(`ENC ${enc}`, 10, -8, 20);
        trace.push(await soundWord(handle.runtime, device, track, index));
      }
      expect(trace.at(-1)!, `ENC ${enc} lowered index ${index} of track ${track}: ${trace.map((v) => v.toString(16))}`).toBeLessThanOrEqual(target);
      return trace;
    }

    async function onPage(page: string) {
      await withViewObserver(handle.runtime.dk, events, async (base, generation) => {
        await landOnPage(handle.runtime, viewWatch(handle.runtime.dk, generation), page, base);
      });
    }

    // The stock chain of the peer (gain, filter, amp) runs on a digikit voice (finding 196): the AMP and FILTER pages shape SHOT like a stock machine. The pages are driven
    // through the encoders the way a user does; the numbers are the captured PCM's (window RMS, note length). Encoders of the pages (discovered on the device, st 1.42):
    // AMP page B = HOLD (index 41), C = DEC (index 42); FLTR page E = FREQ (index 28).
    const AMP_HOLD = 41, AMP_DEC = 42, FILTER_FREQ = 28;
    test('the AMP page shortens the SHOT note', async () => {
      await chooseShot(SHOT_TRACK);
      const wide = envelope(await playNote('shot-amp-default', SHOT_TRACK));
      await handle.runtime.ui.tap(`TRIG ${SHOT_TRACK}`, { until: { drained: true } });
      await onPage('AMP');
      const holdTrace = await turnDownTo(SHOT_TRACK, 'B', AMP_HOLD, 0x0800);
      const decTrace = await turnDownTo(SHOT_TRACK, 'C', AMP_DEC, 0x0800);
      const short = envelope(await playNote('shot-amp-short', SHOT_TRACK));
      const report = JSON.stringify({ wide, short, holdTrace, decTrace });
      console.log(`AMPREPORT ${report}`);
      expect(short.lengthMs, `a short AMP ends the note earlier; ${report}`).toBeLessThan(wide.lengthMs * 0.5);
      await handle.runtime.session.expectNoFault('AMP page on SHOT');
    });

    test('the FLTR page lowers the level of the SHOT note', async () => {
      await chooseShot(SECOND_TRACK);
      const open = envelope(await playNote('shot-filter-open', SECOND_TRACK));
      await handle.runtime.ui.tap(`TRIG ${SECOND_TRACK}`, { until: { drained: true } });
      await onPage('FLTR');
      const trace = await turnDownTo(SECOND_TRACK, 'E', FILTER_FREQ, 0x1000);
      const dark = envelope(await playNote('shot-filter-low', SECOND_TRACK));
      const report = JSON.stringify({ open, dark, trace });
      console.log(`FLTRREPORT ${report}`);
      expect(dark.total, `a low cutoff lowers the level; ${report}`).toBeLessThan(open.total * 0.3);
      await handle.runtime.session.expectNoFault('FLTR page on SHOT');
    });

    // The peer's PC samples while SHOT plays: the cost of the stock machine stage that the digikit voice overwrites (finding 196).
    test('peer profile while SHOT plays', async () => {
      const { session } = handle.runtime;
      await chooseShot(SHOT_TRACK);
      await session.client.call('cf.profile', { core: 'peer', enable: true });
      await playNote('profiled', SHOT_TRACK);
      const p = await session.client.call<{ pc_samples?: [string, number][]; icount?: number; frames_taken?: number; isr_instructions?: number }>('cf.profile', { core: 'peer' });
      console.log(`PEERPROFILE ${JSON.stringify({ icount: p.icount, frames: p.frames_taken, isr: p.isr_instructions, top: p.pc_samples ?? [] })}`);
      await session.client.call('cf.profile', { core: 'peer', enable: false });
    });

    test('stock track 1 still sounds at its usual level with SHOT on track 3', async () => {
      const loaded = await playNote('stock-loaded', 1);
      expect(loaded.peakDb).toBeGreaterThan(-55);
      expect(Math.abs(loaded.peakDb - stock.peakDb), `loaded ${JSON.stringify({ ...loaded, mono: undefined })} stock ${JSON.stringify({ ...stock, mono: undefined })}`).toBeLessThan(8);
    });
  }
});
