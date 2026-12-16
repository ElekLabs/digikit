import fs from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { trackApi } from './shot-support.ts';
import { trackSetup, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { DEVICES } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash, seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { storeSampleCard } from './store-sample-card.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { repoRoot } from '@digi/test-support';
import { grid, placeOf } from '@digi/regression/runtime/glyph-screen.ts';
import { afterAll, describe, expect, test } from 'vitest';
import { NOTE_SECONDS, PLOT, expectPlayhead, toneWav } from './wave-playhead.ts';

// SHOT's wave page draws a line where the voice of its track is playing. The page asks for the position (DK_PAGE_PLAYHEAD); the machines service publishes the track while the page is on top
// and redraws it while the voice sounds; the voice runs on the SHARC. A real TRIG press plays the note, and the screen is the only place the firmware's view, the redraw and the DSP's published
// frame meet: before the note the plot is still, while it sounds a line shows and moves later, a second note sends it back to the newer note, and after the note ends it is gone.
// Frames with the line are saved (4x PNG) to the folder named by DK_WAVE_FRAMES (default out/wave-frames).

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const SHOT_TRACK = 3;
const samplePath = 'playhead-fixture';
const FOLDER = 'playheadproof';
const PAGE_KEY = 'SRC';

for (const device of DEVICES)
  describe(`SHOT wave page playhead on the ${device}`, () => {
    const profile = deviceProfile(device);
    let dir: string | undefined;
    afterAll(() => {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
      handle.runtime.session.keepDiagnostics();
    });
    const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
    const stockPool = profile.storage?.samples === 'stock-rpc';
    const shotPack = pack(shot);
    const debugPack = pack(debug);
    const handle = runtimeRig(device, 'SHOT wave playhead', {
      lifecycle: 'fresh',
      image: { kind: 'daemon' },
      fresh: true,
      // the voice runs on the SHARC; without it nothing publishes a position
      dsp: 'sharc',
      safety: { policy: 'off' },
      cards: { async cardImage() {
        const made = await storeSampleCard(device, { prefix: 'wave-playhead', name: samplePath, shotPack, debugPack, wav: toneWav(NOTE_SECONDS), extra: stockPool ? [pack('test/track-select'), pack('test/stock-pool')] : [] });
        dir = made.dir;
        if (!stockPool) {
          const hex = Buffer.from(samplePath).toString('hex');
          seedSettingsCard(made.card, device, [[`${shot}/pool.0`, hex], [`${shot}/pool.1`, hex]]);
        }
        return made.card;
      } },
    }).fresh();

    test('a note draws a line that moves later, a newer note takes it back, and it is gone when the note ends', async () => {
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
        const file = prepareUpload(sample, 'a.wav', toneWav(NOTE_SECONDS));
        await backend.put(FOLDER, file);
        expect(await select(`/${FOLDER}/a`, 0), 'pool entry 0 takes the tone').toBe(0);
        expect((await untilReady(0)).state, 'pool entry 0 is ready').toBe(3);
      }
      // the machine page shows the overlay page or the wave page, whichever follows the page the track had; the page key moves on to the wave page, where the slot glyph is gone
      const overlay = (s: boolean[][]) => placeOf(s, 'play/slot', true) !== undefined;
      const waveDrawn = (s: boolean[][]) => s.slice(PLOT.y, PLOT.y + PLOT.h).filter((row) => row[PLOT.x + 40]).length >= 5;
      await ui.tap(`TRIG ${SHOT_TRACK}`, { until: { state: () => grid(session), done: (s) => overlay(s) || waveDrawn(s), what: 'TRIG shows a page of SHOT', withinMs: 10_000 } });
      if (overlay(await grid(session))) await ui.tap(PAGE_KEY, { until: { state: () => grid(session), done: (s) => !overlay(s), what: 'the page key moves to the wave page', withinMs: 10_000 } });
      await expectPlayhead(session, {
        trig: (until) => ui.tap(`TRIG ${SHOT_TRACK}`, { holdMs: 40, until }),
        again: (until) => ui.tap(`TRIG ${SHOT_TRACK}`, { holdMs: 40, until }),
        frames: process.env.DK_WAVE_FRAMES ?? path.join(repoRoot(), 'out/wave-frames'),
        name: `${device}-playhead`,
      });
      await session.expectNoFault(`wave page playhead on the ${device}`);
    });
  });
