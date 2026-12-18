import fs from 'node:fs';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash, seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { knobIndex, landOnPage, soundObjectAddress, soundWord, viewWatch, type ViewWatch } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { grid, placeOf } from '@digi/regression/runtime/glyph-screen.ts';
import { halfword, pokeHalfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { MS, pollUntil, resolveInputs, scheduledTurns, word } from '@digi/test-support';
import { afterAll, describe, expect, test } from 'vitest';
import { storeSampleCard } from './store-sample-card.ts';
import { NOTE_SECONDS, markerColumn, tapMode, toneWav } from './wave-playhead.ts';
import { seedStockPool } from './shot-support.ts';

// A fine word of START and END (a raw word whose low byte is not zero, a word is unit * 256) must come through everything the firmware does with a stored word, because the turn
// scale of the wave page leaves such words in the sound object. One fact for each test, on the devices whose path differs:
//  - zoom: the turn of START on the zoomed wave page leaves a low byte and moves the marker by a few columns;
//  - project: a save and a load of the project give the same words back;
//  - p-lock: the playback of a p-lock recorded from a fine base puts a word with the same low byte into the frame the voice reads (the DSP transmit frame);
//  - lfo: an LFO on START moves the word the voice reads (the frame) and leaves the stored word as it was.
// Only the firmware shows what these paths do to a word, so no unit test can stand in. The words are read as the firmware stores them (the Sound object) and as the voice receives
// them (the transmit frame, `[fx] lfo_frame` of the device file); no sound is played, so the link DSP is enough.

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const TRACK = 1;
const PAGE_KEY = 'SRC';
const START_ENC = 'ENC E';
const END_ENC = 'ENC H';
const ZOOM_ENC = 'ENC G';
const STEP = 4;
/** The word of the destination of LFO 1 in the sound array (finding 149, "The knob words"). */
const LFO_DEST = 4;
const FINE_START = 0x3412;
const FINE_END = 0x5634;

for (const device of DEVICES)
  describe(`SHOT fine START and END words on the ${device}`, () => {
    const profile = deviceProfile(device);
    const machine = profile.adapter!.machine!;
    const { fx } = profile as unknown as {
      fx: { lfo_frame: number; lfo_frame_stride: number; lfo_frame_words: number; lfo_phase: number; lfo_live: number };
    };
    const START = knobIndex(device, machine.param_slots![1]!);
    const END = knobIndex(device, machine.param_slots![2]!);
    let dir: string | undefined;
    afterAll(() => {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
      handle.runtime.session.keepDiagnostics();
    });
    const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
    const stockPool = profile.storage?.samples === 'stock-rpc';
    const shotPack = pack(shot);
    const debugPack = pack(debug);
    const handle = runtimeRig(device, 'SHOT fine words', {
      lifecycle: 'fresh',
      image: { kind: 'daemon' },
      fresh: true,
      dsp: 'link',
      safety: { policy: 'off' },
      cards: {
        async cardImage() {
          const made = await storeSampleCard(device, {
            prefix: 'wave-fine',
            name: 'fine-fixture',
            shotPack,
            debugPack,
            wav: toneWav(NOTE_SECONDS),
            extra: stockPool ? [pack('test/track-select'), pack('test/stock-pool')] : [],
            syx: resolveInputs(device, FIRMWARE[device]).syx,
          });
          dir = made.dir;
          // the zoom test needs a sample of some length on the page: a pool entry that holds the tone
          if (!stockPool) seedSettingsCard(made.card, device, [[`${shot}/pool.0`, Buffer.from('fine-fixture').toString('hex')]]);
          return made.card;
        },
      },
    }).fresh();

    let events: RuntimeEvents | undefined;
    const prepare = async () => {
      const rt = handle.runtime;
      if (events) return rt;
      await expectRuntimeBoot(rt);
      events = await rt.listen({ fromBoot: true });
      const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
      const setup = trackSetup(rt.dk, events, {
        ready: { clock: rt.clock, withinMs: 30_000 },
        runTime: { first: dynamicRange(device)[0], modules: () => rt.dk.modules() },
      });
      await setup.setMachine(TRACK - 1, assigned.args[1]!);
      if (stockPool) {
        const seeded = await seedStockPool(rt, 'finewords', ['a'], toneWav(NOTE_SECONDS));
        expect(seeded, 'pool entry 0 takes the tone and is ready').toEqual({ taken: [0], states: [3] });
      }
      return rt;
    };
    const rt = () => handle.runtime;
    const stored = (index: number) => soundWord(rt(), device, TRACK, index);
    const poke = async (index: number, value: number) => {
      const at = (await soundObjectAddress(rt(), device, TRACK)) + 0x14 + 2 * index;
      await pokeHalfword(rt().session, at, value);
    };
    /** Word `index` (25 on) of voice slot `slot` in the DSP transmit frame: what the voice receives. */
    const sent = (index: number, slot = 0) => halfword(rt().session, fx.lfo_frame + fx.lfo_frame_stride * slot + 2 * (index - 25));
    const slots = () => (device === 'dn2' ? Array.from({ length: 16 }, (_, s) => s) : [0]);

    /** On a page of SHOT with START and END on their encoders (the page with the overlay), and the turn of one encoder until its word moved. */
    const onPage = async (body: (turn: (enc: string, index: number) => Promise<number>, zoom: (detents: number) => Promise<void>) => Promise<void>) => {
      const { dk, session, ui } = rt();
      await withViewObserver(dk, events!, async (base, generation) => {
        const watch: ViewWatch = viewWatch(dk, generation);
        await landOnPage(rt(), watch, PAGE_KEY, base);
        const turns = scheduledTurns(session, rt().clock);
        // the page key walks SHOT's pages: the first press lands on whichever follows the page the track had, so press again until the page with the overlay (where START is ENC E) is drawn
        const drawn = (screen: boolean[][]) => placeOf(screen, 'play/slot', true) !== undefined;
        let shown = false;
        for (let press = 0; press < 3 && !shown; press++) {
          try {
            await pollUntil(rt().clock, () => grid(session), drawn, { withinMs: 3000, intervalMs: 250, message: 'the overlay is drawn' });
            shown = true;
          } catch {
            const before = JSON.stringify(await grid(session));
            await ui.tap(PAGE_KEY, {
              until: { state: () => grid(session), done: (screen) => JSON.stringify(screen) !== before, withinMs: 3000, what: 'the page key shows the next page' },
            });
          }
        }
        expect(shown, 'the page with the overlay is on the screen').toBe(true);
        await body(async (enc, index) => {
          try {
            try {
              return (await turns.turnUntilMoved(enc, () => stored(index), STEP)).value;
            } catch (up) {
              const refused = await events!.tryUntil('PARAM_REFUSED', () => true, { withinMs: 50 });
              console.info(`wave-fine-words ${device}: ${enc} up did not move: ${up}; PARAM_REFUSED ${refused ? refused.args.map((a) => a | 0).join(' ') : 'none'}`);
              return (await turns.turnUntilMoved(enc, () => stored(index), -STEP)).value;
            }
          } catch (e) {
            const words = await Promise.all([START, END].map(async (i) => (await stored(i)).toString(16)));
            throw new Error(`${e}; START ${words[0]}, END ${words[1]}`, { cause: e });
          }
        }, (detents) => turns.burst(ZOOM_ENC, 4, detents));
      });
    };

    test('p-lock: the playback of a p-lock recorded from a fine base reaches the voice with its low byte', async () => {
      await prepare();
      const { session, ui } = rt();
      await onPage(async (turn) => {
        // the stock encoder filter (finding 201) swallows the first counts after rest: turn START once, and the lock turn below comes through; then the fine base word is set
        await turn(START_ENC, START);
        await poke(START, FINE_START);
        const keys = (name: string) => session.key(name);
        const { client } = session;
        const turns = scheduledTurns(session, rt().clock);
        // GRID RECORDING, a trig on step 1 (the press leaves the overlay page for the step page: wait for it), turns of START under the held step key (the stock page records the
        // lock), RECORDING off, PLAY. The result is the one wait below: the frame the voice reads.
        const before = JSON.stringify(await grid(session));
        await tapMode(rt(), 'RECORD');
        await ui.tap(`TRIG ${TRACK}`, { holdMs: 40, until: { state: () => grid(session), done: (s) => JSON.stringify(s) !== before, what: 'the trig press changes the screen', withinMs: 5000 } });
        const stepKey = keys(`TRIG ${TRACK}`);
        await client.inputButton(stepKey, true);
        // one event at a time, each read back: the base word is read after each (a turn that the held key has not taken yet would move it), which also gives the firmware its key before the next event
        for (let i = 0; i < 8; i++) {
          await turns.burst(START_ENC, 1, STEP);
          expect(await stored(START), `event ${i} of the lock turn leaves the base word`).toBe(FINE_START);
        }
        await client.inputButton(stepKey, false);
        await tapMode(rt(), 'RECORD');
        await tapMode(rt(), 'PLAY');
        const HOLD = 40 * MS;
        const seen: string[] = [];
        await pollEmulated(
          session,
          async () => {
            const words = await Promise.all(slots().map((s) => sent(START, s)));
            seen.push(words.map((w) => w.toString(16)).join(','));
            return words;
          },
          (words) => words.some((w) => (w & 0xff) === 0x12 && w !== FINE_START),
          { emulatedMs: 8000, intervalMs: 20, message: () => `no slot of the frame holds a p-locked START with low byte 12; last reads ${seen.slice(-6).join(' | ')}` },
        );
        await client.inputTap(keys('STOP'), HOLD);
      });
      expect(await stored(START), 'the base word stays under a p-lock turn').toBe(FINE_START);
    });

    test('lfo: an LFO on START moves the word the voice reads and leaves the stored word', async () => {
      await prepare();
      const { session } = rt();
      await poke(START, FINE_START);
      // LFO 1 of track 1: free running, no fade, depth +-0x2000, a fast rate and START's index as the destination, all by MIDI CC (channel 1), as the rig of the lfo service sets them
      for (const [cc, value] of [[108, 0], [104, 64], [109, 80], [102, 112], [103, 5], [105, START]] as const) await sendCc(rt(), 1, cc, value);
      const accepted = await pollEmulated(session, () => stored(LFO_DEST), (w) => w === START << 8, { emulatedMs: 1000, intervalMs: 20, message: 'the DEST controller takes the index of START' }).then(
        () => true,
        () => false,
      );
      if (!accepted) {
        // The Digitakt II's DEST controller clamps the index of START (and of END, PLAY and SMP) to 25: the stock knobs at those places are no LFO destinations there (measured: CC 105
        // of 26 to 31 leaves 25). The tick reads the destination from the audio side's mirror of the sound (finding 149: `lfo_live` is the smoothed copy of that mirror, 0x2810 on), so the
        // destination and the base word are written there to ask the only question left: does the voice's word follow an LFO that is set on START whatever way it got there.
        const mirror = fx.lfo_live - 0x2810;
        await pokeHalfword(session, mirror + 2 * LFO_DEST, START << 8);
        await pokeHalfword(session, mirror + 2 * START, FINE_START);
      }
      // the smoother glides the word to its base and the LFO swings it: read the frame until its swing is wide (the full swing at this depth is about 0x4000)
      const reads: number[] = [];
      try {
        await pollEmulated(
          session,
          async () => {
            reads.push(await sent(START));
            return Math.max(...reads) - Math.min(...reads);
          },
          (swing) => swing > 0x400,
          { emulatedMs: 4000, intervalMs: 12, message: () => `the voice's START does not move (reads ${reads.slice(-12).map((r) => r.toString(16)).join(' ')})` },
        );
      } catch (e) {
        // where does the LFO output go? the LFO's own knob words, the phase, and which words of the live row and of the frame vary
        const lfoWords = await Promise.all([1, 2, 3, 4, 5, 6, 7, 8].map(async (i) => (await stored(i)).toString(16)));
        const phase = [await word(session, fx.lfo_phase)];
        const live = new Map<number, number[]>();
        const frames = new Map<number, number[]>();
        for (let n = 0; n < 40; n++) {
          if (n === 1) phase.push(await word(session, fx.lfo_phase));
          for (let i = 25; i < 70; i++) live.set(i, [...(live.get(i) ?? []), await halfword(session, fx.lfo_live + 2 * i)]);
          for (let i = 25; i < 25 + fx.lfo_frame_words; i++) frames.set(i, [...(frames.get(i) ?? []), await sent(i)]);
          await session.client.runUntil({ elapsed: Number((await session.status()).elapsed) + 20 * MS });
        }
        const varying = (m: Map<number, number[]>) => [...m].filter(([, v]) => Math.max(...v) !== Math.min(...v)).map(([i, v]) => `${i}:${Math.min(...v).toString(16)}-${Math.max(...v).toString(16)}`);
        throw new Error(`${e}; LFO 1 words 1..8 ${lfoWords.join(' ')}; phase ${phase.map((p) => p.toString(16)).join(' ')}; live row words that vary ${varying(live).join(' ') || 'none'}; frame words that vary ${varying(frames).join(' ') || 'none'}; START index ${START}`, { cause: e });
      }
      expect(await stored(START), 'the stored word is as it was').toBe(FINE_START);
    });

    test('zoom: on the zoomed wave page a turn of START moves a fine step and the marker by a few columns', async () => {
      await prepare();
      const { session, ui } = rt();
      await poke(START, 0x1000);
      await onPage(async (turn, zoom) => {
        // the page with the overlay is on the screen; the page key walks on to the wave page, whose plot has the markers and the zoom
        await ui.tap(PAGE_KEY, {
          until: { state: () => grid(session), done: (screen) => placeOf(screen, 'play/slot', true) === undefined && markerColumn(screen) !== undefined, what: 'the page key shows the wave page', withinMs: 10_000 },
        });
        // 16 steps of the zoom are a ratio of 4: a column is about 85 raw words, below the unit of 256
        const unzoomed = await grid(session);
        await zoom(4);
        // the page sets its turn scale when it draws: the frame that shows the zoom is the one after which a turn is fine
        await pollEmulated(session, () => grid(session), (s) => s.some((row, y) => row.some((lit, x) => lit !== unzoomed[y]![x])), { emulatedMs: 4000, intervalMs: 100, message: 'the zoom is drawn' });
        try {
          const before = markerColumn(await grid(session));
          const fine = await turn(START_ENC, START);
          expect(fine & 0xff, `the turn left a low byte (word ${fine.toString(16)})`).not.toBe(0);
          expect(fine - 0x1000, `the turn moved START by less than a unit (word ${fine.toString(16)})`).toBeLessThan(256);
          const after = markerColumn(
            await pollEmulated(session, () => grid(session), (s) => {
              const column = markerColumn(s);
              return column !== undefined && column !== before;
            }, { emulatedMs: 4000, intervalMs: 100, message: 'the marker moves on the plot' }),
          );
          expect(Math.abs(after! - before!), `the marker moved by a few columns (from ${before} to ${after})`).toBeLessThanOrEqual(3);
        } finally {
          await zoom(-4); // the zoom is the page's, kept per track: the next test starts whole
        }
      });
    });

    // Last: the project menu flow arms the view observer for its own waits (`until: { view }`) and leaves it armed, and `onPage` arms its own.
    test('project: a save and a load give a fine START and END back', async () => {
      await prepare();
      await poke(START, FINE_START);
      await poke(END, FINE_END);
      let start = 0;
      let end = 0;
      // the turn is the firmware's own setter, so the kit counts as changed and the save writes it; the step adds whole units to the word as it is
      await onPage(async (turn) => {
        start = await turn(START_ENC, START);
        end = await turn(END_ENC, END);
      });
      console.info(`wave-fine-words ${device}: after the turns START ${start.toString(16)}, END ${end.toString(16)}`);
      expect([start & 0xff, end & 0xff], `the turn kept the low bytes (START ${start.toString(16)}, END ${end.toString(16)})`).toEqual([0x12, 0x34]);
      await savePanelProject(rt());
      await poke(START, 0x1000);
      await poke(END, 0x2000);
      await loadPanelProject(rt());
      const after = await pollEmulated(rt().session, async () => [await stored(START), await stored(END)], (w) => w[0] === start && w[1] === end, {
        emulatedMs: 4000,
        message: `the load gives START ${start.toString(16)} and END ${end.toString(16)} back`,
      }).catch(async (e) => {
        throw new Error(`${e}; read START ${(await stored(START)).toString(16)}, END ${(await stored(END)).toString(16)}`);
      });
      expect(after).toEqual([start, end]);
    });
  });
