import fs from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { sampleWav } from '@digi/regression/runtime/fixtures.ts';
import { trackApi } from './shot-support.ts';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { DEVICES } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash, seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { storeSampleCard } from './store-sample-card.ts';
import { landOnPage, storedKnobWord, viewWatch, type ViewWatch } from '@digi/regression/runtime/machine-list.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { pollUntil, repoRoot, scheduledTurns } from '@digi/test-support';
import { area, grid } from '@digi/regression/runtime/glyph-screen.ts';
import { afterAll, describe, expect, test } from 'vitest';

// A turn of SHOT's SMP encoder steps the sample slot on the devices that draw SHOT's own controls over the stock page (the devices of the default run), as it does on the
// Syntakt (syntakt/smp-turn.device.test.ts, which reads our glyph where these read the overlay's boxes). The service owns the turn and the draw of its rows; only the firmware shows
// that the turn reaches the sound object, so the test turns the encoder, reads SMP as the sound object stores it and checks that the slot box repaints. A turn under the selected
// track's own TRIG key is a p-lock the stock page records: the base slot stays. Where the device has a stock TUNE knob (`[adapter.machine] tune_slot`), a turn of it moves the tune box
// to whole semitones: the module reads the stock word in its declared units (3/8 semitone each), so a whole semitone never draws the fraction digits of the box.

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const SHOT_TRACK = 3;
const tap = { holdMs: 40, until: { drained: true } } as const;
const samplePath = 'turn-fixture';
const FOLDER = 'turnproof';
// The stock encoder moves a word of these pages by one unit (0x100) for a turn of 4 detents at the pace of scheduledTurns' default; a single detent is below a unit.
const STEP = 4;
// The encoders of SHOT's control page (src/module.c dk_machine_page_bind: PITCH 0, SMP 3); the words they turn sit in the stock slots of [adapter.machine] (param_slots, tune_slot).
// the machine page's logical key; the panel of the Digitone II prints it SYN
const PAGE_KEY = 'SRC';
// The overlay's boxes (modules/machine/digikit/shot/src/pages.c): the tune box at the canvas origin, the slot box 76 px right of it, both 22 x 17.
const BOX = { w: 22, h: 17, slotDx: 76, pointX: 3, pointY: 14 } as const;

/** The screen positions of the 22 x 17 frames whose four sides are lit. */
function boxes(screen: boolean[][]): { x: number; y: number }[] {
  const hits: { x: number; y: number }[] = [];
  for (let y = 0; y + BOX.h <= screen.length; y++)
    for (let x = 0; x + BOX.w <= screen[0]!.length; x++) {
      const row = (r: number) => screen[y + r]!.slice(x, x + BOX.w).every(Boolean);
      const col = (c: number) => screen.slice(y, y + BOX.h).every((line) => line[x + c]);
      if (row(0) && row(BOX.h - 1) && col(0) && col(BOX.w - 1)) hits.push({ x, y });
    }
  return hits;
}

/** The screen position of the tune box: the left one of the two frames of the overlay on the page. */
function tuneBox(screen: boolean[][]): { x: number; y: number } {
  const hits = boxes(screen).filter((b) => boxes(screen).some((o) => o.y === b.y && o.x === b.x + BOX.slotDx));
  expect(hits, 'one tune box on the page').toHaveLength(1);
  return hits[0]!;
}

for (const device of DEVICES)
  describe(`SHOT SMP turn on the ${device} overlay`, () => {
    const profile = deviceProfile(device);
    let dir: string | undefined;
    afterAll(() => {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
      handle.runtime.session.keepDiagnostics();
    });
    const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
    // the pool of a device whose samples are the stock +Drive is the borrowed stock pool: entries are added by path once the files are on the card (test/track-select)
    const stockPool = profile.storage?.samples === 'stock-rpc';
    const shotPack = pack(shot);
    const debugPack = pack(debug);
    const handle = runtimeRig(device, 'SHOT SMP turn', {
      lifecycle: 'fresh',
      image: { kind: 'daemon' },
      fresh: true,
      // the slot box shows a number only for a pool entry the DSP took: without the SHARC a store entry stays missing (a cross for every slot)
      dsp: 'sharc',
      safety: { policy: 'off' },
      cards: { async cardImage() {
        const made = await storeSampleCard(device, { prefix: 'smp-turn', name: samplePath, shotPack, debugPack, extra: stockPool ? [pack('test/track-select'), pack('test/stock-pool')] : [] });
        dir = made.dir;
        // Pool slots 0 and 1 both name the store file where the device's samples are the digikit store; on the stock backend the files go to the +Drive after boot.
        if (!stockPool) {
          const hex = Buffer.from(samplePath).toString('hex');
          seedSettingsCard(made.card, device, [[`${shot}/pool.0`, hex], [`${shot}/pool.1`, hex]]);
        }
        return made.card;
      } },
    }).fresh();

    test('a turn of SMP steps the slot and repaints its box, a p-lock turn leaves it, a whole semitone of TUNE draws whole', async () => {
      const rt = handle.runtime;
      const { dk, session, ui } = rt;
      await expectRuntimeBoot(rt);
      const events: RuntimeEvents = await rt.listen({ fromBoot: true });
      const assigned = await events.until(
        'MACHINE_TYPE_ASSIGNED',
        (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'),
        { withinMs: 1000 },
      );
      const setup = trackSetup(dk, events, {
        ready: { clock: rt.clock, withinMs: 30_000 },
        runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
      });
      await setup.setMachine(SHOT_TRACK - 1, assigned.args[1]!);
      if (stockPool) {
        const sample = await Sample.create(Uint8Array.from(fs.readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
        const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
        await backend.mkdir(FOLDER);
        const { select, settle: untilReady } = trackApi(rt);
        for (const [index, name] of ['a', 'b'].entries()) {
          const file = prepareUpload(sample, `${name}.wav`, sampleWav(1));
          await backend.put(FOLDER, file);
          expect(await select(`/${FOLDER}/${name}`, index), `pool entry ${index} takes ${name}`).toBe(0);
          expect((await untilReady(index)).state, `pool entry ${index} is ready`).toBe(3);
        }
      }
      const machine = profile.adapter!.machine!;
      const smpPosition = machine.param_slots![0]!;
      const smpOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, smpPosition)) >> 8;
      expect(await smpOf(), 'SHOT starts with its default SMP').toBe(0);
      const smpEnc = 'ENC D';

      await withViewObserver(dk, events, async (base, generation) => {
        const watch: ViewWatch = viewWatch(dk, generation);
        await ui.tap(`TRIG ${SHOT_TRACK}`, tap);
        await landOnPage(rt, watch, PAGE_KEY, base);
        const turns = scheduledTurns(session, rt.clock);
        const settled = (find: (screen: boolean[][]) => boolean, message: string) =>
          pollUntil(rt.clock, () => grid(session), find, { withinMs: 10_000, intervalMs: 250, message: () => message });
        const drawn = (s: boolean[][]) => boxes(s).some((b) => boxes(s).some((o) => o.y === b.y && o.x === b.x + BOX.slotDx));
        // The page key walks the machine's pages (the machine page with the overlay, then the waveform page): the first press lands on whichever follows the page the
        // track had, so press again until the page with the overlay is on the screen.
        let start: boolean[][] | undefined;
        for (let press = 0; press < 2 && !start; press++) {
          try {
            start = await pollUntil(rt.clock, () => grid(session), drawn, { withinMs: 3000, intervalMs: 250, message: () => 'the overlay is drawn' });
          } catch {
            await ui.tap(PAGE_KEY, { until: { drained: true } });
          }
        }
        start ??= await settled(drawn, 'the overlay is drawn');
        const box = tuneBox(start);
        const slotBox = (screen: boolean[][]) => area(screen, box.x + BOX.slotDx, box.y, BOX.w, BOX.h);
        const slot0 = slotBox(start);

        await turns.burst(smpEnc, 1, STEP);
        await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 4000, message: 'a turn of +1 on SMP moves it to slot 1' });
        const slot1 = slotBox(await settled((s) => slotBox(s) !== slot0, 'the slot box repaints after a turn of +1'));
        await turns.burst(smpEnc, 1, -STEP);
        await pollEmulated(session, smpOf, (n) => n === 0, { emulatedMs: 4000, message: 'a turn of -1 on SMP moves it back to slot 0' });
        await settled((s) => slotBox(s) === slot0, 'the slot box shows slot 0 again');
        await turns.burst(smpEnc, 1, STEP);
        await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 4000, message: 'slot 1 again' });
        await settled((s) => slotBox(s) === slot1, 'the slot box shows slot 1 again');

        // a turn under the selected track's own step key is a p-lock the stock page records: the service leaves it to the page, so the base slot stays
        const stepKey = session.key(`TRIG ${SHOT_TRACK}`);
        await session.client.inputButton(stepKey, true);
        await turns.burst(smpEnc, 1, STEP);
        await session.client.inputButton(stepKey, false);
        await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 1500, message: 'the base slot stays 1 after a turn under a step key' });
        expect(await smpOf(), 'a p-lock turn leaves the base slot at 1').toBe(1);

        // TUNE: the module reads the stock word in its declared units; a turn of one whole semitone must draw a whole number, never the fraction point of the box
        if (machine.tune_slot !== undefined) {
          const tuneEnc = 'ENC A';
          const tuneOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, machine.tune_slot!)) >> 8;
          const tune0 = await tuneOf();
          const point = (s: boolean[][]) => s[box.y + BOX.pointY]![box.x + BOX.pointX]!;
          expect(point(await grid(session)), 'no fraction at rest').toBe(false);
          await turns.burst(tuneEnc, 1, STEP);
          await pollEmulated(session, tuneOf, (n) => n === tune0 + 1, { emulatedMs: 4000, message: 'a turn of the stock TUNE knob moves its word by one semitone' });
          const tuned = await settled((s) => area(s, box.x, box.y, BOX.w, BOX.h) !== area(start, box.x, box.y, BOX.w, BOX.h), 'the tune box repaints after a turn of TUNE');
          expect(point(tuned), 'one semitone of TUNE draws a whole number: the module reads declared units (3/8 semitone each)').toBe(false);
        }
      });
      await session.expectNoFault(`SMP turn on the ${device} overlay`);
    });
  });
