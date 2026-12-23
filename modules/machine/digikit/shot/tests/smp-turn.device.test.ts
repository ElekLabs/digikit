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
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { storeSampleCard } from './store-sample-card.ts';
import { landOnPage, storedKnobWord, viewWatch, type ViewWatch } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { pollUntil, repoRoot, scheduledTurns } from '@digi/test-support';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { area, found, glyphById, glyphSet, grid } from '@digi/regression/runtime/glyph-screen.ts';
import { afterAll, describe, expect, test } from 'vitest';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "a turn of SMP reaches the sound object through the firmware's own setter, a turn under the track's step key stays a p-lock of the stock page, and the stock TUNE word reaches the module in its declared units",
  dsp: 'link',
  modules: ['digikit/shot', 'core/services/machines', 'core/services/samples', 'digikit/debug'],
  incidental: [{ module: 'digikit/debug', reason: 'reports module load status' }],
  // dt2 draws its samples from the stock pool and dn2 from the DDR one; only the stock one needs the fixtures that add pool entries
  variants: [
    {
      devices: { where: 'capabilities.sample_pool', is: 'ddr' },
    },
    {
      devices: { where: 'capabilities.sample_pool', is: 'stock' },
      modules: ['test/track-select', 'test/stock-pool'],
      incidental: [
        {
          module: 'test/track-select',
          reason:
            'adds the pool entries by path on a device whose samples are the stock +Drive; no behaviour of it is asserted',
        },
        {
          module: 'test/stock-pool',
          reason: 'the borrowed stock pool those entries live in; no behaviour of it is asserted',
        },
      ],
    },
  ],
  plusdrive: true,
  dksampleWasm: true,
});

// A turn of SHOT's SMP encoder steps the sample slot on the devices that draw SHOT's own controls over the stock page (the devices of the default run), as it does on the
// Syntakt (syntakt/smp-turn.device.test.ts, which reads our glyph where these read the overlay's boxes). The service owns the turn and the draw of its rows; only the firmware shows
// that the turn reaches the sound object, so the test turns the encoder, reads SMP as the sound object stores it and checks that the slot box repaints. A turn under the selected
// track's own TRIG key is a p-lock the stock page records: the base slot stays. Where the device has a stock TUNE knob (`[adapter.machine] tune_slot`), a turn of it moves its word by one
// semitone and repaints the tune glyph.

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
// The overlay (modules/machine/digikit/shot/src/pages.c): the slot cell is the slot icon (`play/slot`) and the slot number to its right, the tune glyph (`widget/tune`) sits in the first
// cell. Each is found by its own glyph on the screen; the area read for a change is the glyph's place, 22 px wide for the icon with a two-digit number.
const SLOT_AREA = { w: 22, h: 17 } as const;

/** The tune dot's place from the tune glyph's top left, read from the header pages.c draws it with. */
function shotTuneDot(): { x: number; y: number } {
  const header = fs.readFileSync(path.join(repoRoot(), 'modules/machine/digikit/shot/src/shot.h'), 'utf8');
  const at = (axis: 'X' | 'Y') => Number(new RegExp(`SHOT_TUNE_DOT_${axis}\\s*=\\s*(\\d+)`).exec(header)?.[1]);
  const dot = { x: at('X'), y: at('Y') };
  expect(Number.isInteger(dot.x) && Number.isInteger(dot.y), 'SHOT_TUNE_DOT_X/Y in shot.h').toBe(true);
  return dot;
}

/** The one place of the glyph `id` (its first frame, the slot icon, or any frame of the tune glyph) on the screen. */
function placeOf(screen: boolean[][], id: string, firstFrameOnly: boolean): { x: number; y: number; w: number; h: number } | undefined {
  const glyph = glyphById(glyphSet(), id);
  const places = new Set(found(screen, glyph).filter((h) => !firstFrameOnly || h.frame === 0).map((h) => `${h.x},${h.y}`));
  if (places.size === 0) return undefined;
  expect(places.size, `one ${id} on the page`).toBe(1);
  const [x, y] = [...places][0]!.split(',').map(Number);
  return { x: x!, y: y!, w: glyph.w, h: glyph.h };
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
      // link: the slot box shows a number for a pool entry the pool pages were acknowledged for, and link acknowledges them (finding 190); no DSP code, PCM or DSP-written word is read
      dsp: 'link',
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

    test('a turn of SMP steps the slot and repaints its box, a p-lock turn leaves it, a semitone of TUNE repaints the glyph without a fraction dot', async () => {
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
        const drawn = (s: boolean[][]) => placeOf(s, 'play/slot', true) !== undefined;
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
        const slotAt = placeOf(start, 'play/slot', true)!;
        const slotArea = (screen: boolean[][]) => area(screen, slotAt.x, slotAt.y, SLOT_AREA.w, slotAt.h);
        const slot0 = slotArea(start);

        // the stock filter (finding 201) swallows the first counts after rest and after each step: turn until a step comes through
        expect((await turns.turnUntilMoved(smpEnc, smpOf, STEP)).value, 'a turn of +1 on SMP moves it to slot 1').toBe(1);
        const slot1 = slotArea(await settled((s) => slotArea(s) !== slot0, 'the slot box repaints after a turn of +1'));
        expect((await turns.turnUntilMoved(smpEnc, smpOf, -STEP)).value, 'a turn of -1 on SMP moves it back to slot 0').toBe(0);
        await settled((s) => slotArea(s) === slot0, 'the slot box shows slot 0 again');
        expect((await turns.turnUntilMoved(smpEnc, smpOf, STEP)).value, 'slot 1 again').toBe(1);
        await settled((s) => slotArea(s) === slot1, 'the slot box shows slot 1 again');

        // a turn under the selected track's own step key is a p-lock the stock page records: the service leaves it to the page, so the base slot stays
        const stepKey = session.key(`TRIG ${SHOT_TRACK}`);
        await session.client.inputButton(stepKey, true);
        await turns.burst(smpEnc, 1, STEP);
        await session.client.inputButton(stepKey, false);
        await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 1500, message: 'the base slot stays 1 after a turn under a step key' });
        expect(await smpOf(), 'a p-lock turn leaves the base slot at 1').toBe(1);

        // TUNE: the module reads the stock word in its declared units; the tune glyph in the first cell draws the pitch (no number), so a turn of one semitone repaints it
        if (machine.tune_slot === undefined) return;
        const tuneEnc = 'ENC A';
        const tuneOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, machine.tune_slot!)) >> 8;
        const tune0 = await tuneOf();
        const tuneAt = placeOf(start, 'widget/tune', false)!;
        expect(tuneAt, 'the tune glyph is on the page').toBeDefined();
        const tuneArea = (s: boolean[][]) => area(s, tuneAt.x, tuneAt.y, tuneAt.w, tuneAt.h);
        // the fraction dot of the tune cell: lit only between whole semitones, and the module reads the stock word in declared units, so a whole semitone leaves it dark. Its place is
        // SHOT_TUNE_DOT_X/Y of src/shot.h (the one owner pages.c draws with), from the tune glyph's top left; the lit case is asserted by tests/pages-host.c (a stock TUNE turn is whole)
        const dotAt = shotTuneDot();
        const dotLit = (s: boolean[][]) => s[tuneAt.y + dotAt.y]![tuneAt.x + dotAt.x]!;
        expect(dotLit(await grid(session)), 'no fraction dot at rest').toBe(false);
        const tuneStart = tuneArea(await grid(session));
        expect((await turns.turnUntilMoved(tuneEnc, tuneOf, STEP)).value, 'a turn of the stock TUNE knob moves its word by one semitone').toBe(tune0 + 1);
        const tuned = await settled((s) => tuneArea(s) !== tuneStart, 'the tune glyph repaints after a turn of TUNE');
        expect(dotLit(tuned), 'one semitone of TUNE is whole: no fraction dot').toBe(false);
      });
      await session.expectNoFault(`SMP turn on the ${device} overlay`);
    });
  });
