import fs from 'node:fs';
import { trackSetup, withViewObserver } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { landOnPage, soundWord, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { halfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { MS, resolveInputs, scheduledTurns } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { storeSampleCard } from './store-sample-card.ts';
import { NOTE_SECONDS, tapMode, toneWav } from './wave-playhead.ts';

// LOOP and XFD of SHOT are words 29 and 30 of a track's sound on the Digitakt II, which the stock frame builder splits the sample number into (finding 253). Only the firmware
// shows that our two hooks keep them: the knobs write them, the frame the voice reads holds them, and a p-lock, an LFO, a save and a load and a track copy do with them what
// they do with any knob. The stock sample track beside SHOT keeps its split sample number.

const device = 'dt2';
const shot = 'digikit/shot';
const SHOT_TRACK = 2;
const STOCK_TRACK = 1;
const [SAMPLE, LOOP, XFD] = [28, 29, 30];
const PLAY_MODE = 26;
const PAGE_KEY = 'SRC';
const STEP = 4;
/** The word of the destination of LFO 1 in the sound array (finding 149). */
const LFO_DEST = 4;

describeOn('dt2', 'SHOT LOOP and XFD on the dt2', () => {
  const { fx } = deviceProfile(device) as unknown as { fx: { lfo_frame: number; lfo_frame_stride: number } };
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const handle = runtimeRig(device, 'SHOT loop words', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    dsp: 'link',
    safety: { policy: 'off' },
    cards: {
      async cardImage() {
        const made = await storeSampleCard(device, {
          prefix: 'loop-words',
          name: 'loop-fixture',
          shotPack: pack(shot),
          debugPack: pack('digikit/debug'),
          wav: toneWav(NOTE_SECONDS),
          extra: [],
          syx: resolveInputs(device, FIRMWARE[device]).syx,
        });
        dir = made.dir;
        return made.card;
      },
    },
  }).fresh();

  test('the knobs, a p-lock, an LFO, a save, a load and a track copy keep the two words, and a stock sample machine its sample', async () => {
    const rt = handle.runtime;
    await expectRuntimeBoot(rt);
    const events = await rt.listen({ fromBoot: true });
    const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
    const setup = trackSetup(rt.dk, events, { ready: { clock: rt.clock, withinMs: 30_000 }, runTime: { first: dynamicRange(device)[0], modules: () => rt.dk.modules() } });
    await setup.setMachine(SHOT_TRACK - 1, assigned.args[1]!);
    const { session, ui, dk } = rt;
    const { client } = session;
    const stored = (track: number, index: number) => soundWord(rt, device, track, index);
    /** The word of a track in the DSP transmit frame: what the voice receives. */
    const sent = (track: number, index: number) => halfword(session, fx.lfo_frame + fx.lfo_frame_stride * (track - 1) + 2 * (index - 25));
    const words = async (track: number) => [await stored(track, LOOP), await stored(track, XFD)];
    const frame = async (track: number) => [await sent(track, LOOP), await sent(track, XFD)];
    const framed = (track: number, want: number[], message: string) =>
      pollEmulated(session, () => frame(track), (w) => w[0] === want[0] && w[1] === want[1], { emulatedMs: 4000, intervalMs: 20, message: () => message });

    // A sound as today's SHOT leaves it has 0 in both words, its loop is the old one, and the sample number is not rebuilt from them.
    expect(await words(SHOT_TRACK), 'LOOP and XFD of a fresh SHOT sound').toEqual([0, 0]);
    const play = await stored(SHOT_TRACK, PLAY_MODE);
    const sample = await stored(SHOT_TRACK, SAMPLE);
    await framed(SHOT_TRACK, [0, 0], 'the frame of a fresh SHOT sound');
    // the stock track: its words are the split of its sample number
    const stockSample = await stored(STOCK_TRACK, SAMPLE);
    const split = await frame(STOCK_TRACK);
    expect(split, `the frame of the stock track splits its sample number ${stockSample.toString(16)}`).toEqual([(stockSample * 2) & 0x700, (stockSample & 0x7f) << 8]);

    const turns = scheduledTurns(session, rt.clock);
    let set: number[] = [];
    /** TRK held, the track's TRIG key too (which selects the track), and one more key tapped under them. */
    const trackKey = async (action?: string) => {
      const held = [session.key('TRK'), session.key(`TRIG ${SHOT_TRACK}`)];
      for (const key of held) await client.inputButton(key, true);
      if (action) await client.inputTap(session.key(action), 40 * MS);
      else await client.runUntil({ elapsed: Number((await session.status()).elapsed) + 40 * MS });
      for (const key of held.toReversed()) await client.inputButton(key, false);
    };
    await trackKey();
    await withViewObserver(dk, events, async (base, generation) => {
      await landOnPage(rt, viewWatch(dk, generation), PAGE_KEY, base);
      // both pages of SHOT hold LOOP on F and XFD on G, so whichever the page key shows takes the turns
      await turns.turnUntilMoved('ENC F', () => stored(SHOT_TRACK, LOOP), STEP);
      await turns.turnUntilMoved('ENC G', () => stored(SHOT_TRACK, XFD), STEP);
      set = await words(SHOT_TRACK);
      await framed(SHOT_TRACK, set, `the frame holds the turned words ${set}`);

      // a p-lock on step 1: GRID RECORDING, the trig, turns of both under the held step key
      const before = JSON.stringify(await grid(session));
      await tapMode(rt, 'RECORD');
      await ui.tap(`TRIG 1`, { holdMs: 40, until: { state: () => grid(session), done: (s) => JSON.stringify(s) !== before, what: 'the trig press changes the screen', withinMs: 5000 } });
      const step = session.key('TRIG 1');
      await client.inputButton(step, true);
      for (let i = 0; i < 6; i++) {
        await turns.burst('ENC F', 1, STEP);
        await turns.burst('ENC G', 1, STEP);
      }
      await client.inputButton(step, false);
      await tapMode(rt, 'RECORD');
    });
    expect(await words(SHOT_TRACK), 'the sound keeps its words under the p-lock turns').toEqual(set);
    await tapMode(rt, 'PLAY');
    const locked = await pollEmulated(session, () => frame(SHOT_TRACK), (w) => w[0]! > set[0]! && w[1]! > set[1]!, {
      emulatedMs: 8000,
      intervalMs: 20,
      message: () => `the frame never holds the locked words above ${set}`,
    });
    await client.inputTap(session.key('STOP'), 40 * MS);
    console.info(`loop-words: sound ${set}, locked ${locked}`);

    // an LFO on LOOP (channel = track): free running, depth, a fast rate and the word's index as the destination, by MIDI CC
    for (const [cc, value] of [[108, 0], [104, 64], [109, 80], [102, 112], [103, 5], [105, LOOP]] as const) await sendCc(rt, SHOT_TRACK, cc, value);
    await pollEmulated(session, () => stored(SHOT_TRACK, LFO_DEST), (w) => w === LOOP << 8, { emulatedMs: 1000, intervalMs: 20, message: 'the destination takes LOOP' });
    const reads: number[] = [];
    await pollEmulated(
      session,
      async () => {
        reads.push(await sent(SHOT_TRACK, LOOP));
        return Math.max(...reads) - Math.min(...reads);
      },
      (swing) => swing > 0x400,
      { emulatedMs: 4000, intervalMs: 12, message: () => `LOOP in the frame does not move (${reads.slice(-8).join(' ')})` },
    );
    await sendCc(rt, SHOT_TRACK, 109, 64);

    // save, change, load
    await savePanelProject(rt);
    // any change of the word is enough to show that the load brings the saved one back
    await turns.turnUntilMoved('ENC F', () => stored(SHOT_TRACK, LOOP), STEP);
    await loadPanelProject(rt);
    await pollEmulated(session, () => words(SHOT_TRACK), (w) => w[0] === set[0] && w[1] === set[1], { emulatedMs: 4000, message: () => `the load gives ${set} back` });
    await framed(SHOT_TRACK, set, 'the frame after the load');

    // track copy, clear and paste: the copy, clear and paste keys under TRK and the track
    await trackKey('RECORD');
    await trackKey('PLAY');
    await pollEmulated(session, () => words(SHOT_TRACK), (w) => w[0] === 0 && w[1] === 0, { emulatedMs: 4000, message: () => 'a clear of the track leaves 0 in both words' });
    await trackKey('STOP');
    await pollEmulated(session, () => words(SHOT_TRACK), (w) => w[0] === set[0] && w[1] === set[1], { emulatedMs: 4000, message: () => `the paste gives ${set} back` });

    expect([await stored(SHOT_TRACK, PLAY_MODE), await stored(SHOT_TRACK, SAMPLE)], 'PLAY and the sample number of SHOT').toEqual([play, sample]);
    expect([await stored(STOCK_TRACK, SAMPLE), ...(await frame(STOCK_TRACK))], 'the stock track keeps its sample').toEqual([stockSample, ...split]);

    // back on a stock sample machine the locks stay, on what is there the sample bank and slot: the frame builder splits the sample number over them, so the DSP gets
    // the track's own sample on every step, as for a track that never had them
    await setup.setMachine(SHOT_TRACK - 1, 0);
    const own = await stored(SHOT_TRACK, SAMPLE);
    const seen = new Set<string>();
    await tapMode(rt, 'PLAY');
    // one pass of the pattern, the locked step included
    const end = Number((await session.status()).elapsed) + 2500 * MS;
    while (Number((await session.status()).elapsed) < end) {
      await client.runUntil({ elapsed: Number((await session.status()).elapsed) + 20 * MS });
      seen.add([await sent(SHOT_TRACK, SAMPLE), ...(await frame(SHOT_TRACK))].join());
    }
    await client.inputTap(session.key('STOP'), 40 * MS);
    expect([...seen], 'sample number, bank and slot the DSP gets').toEqual([[own, (own * 2) & 0x700, (own & 0x7f) << 8].join()]);
    // the locks were there all along: SHOT plays them again (the change of machine left 0 in the sound)
    await setup.setMachine(SHOT_TRACK - 1, assigned.args[1]!);
    await tapMode(rt, 'PLAY');
    await pollEmulated(session, () => frame(SHOT_TRACK), (w) => w[0]! > 0 && w[1]! > 0, { emulatedMs: 8000, intervalMs: 20, message: () => 'the frame never holds the locked words' });
    await client.inputTap(session.key('STOP'), 40 * MS);
  });
});
