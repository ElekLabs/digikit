// SHOT's wave page on a device with a tone to play, as the playhead tests of that page open it: the card, the machine on its track, the tone in the
// sample pool and the page on the screen (wave-playhead.device.test.ts, wave-trim-preview.device.test.ts).
import fs from 'node:fs';
import { trackSetup, type RuntimeEvents } from '@digi/dk-session';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import type { DEVICES } from '@digi/regression/runtime/devices.ts';
import { grid, placeOf } from '@digi/regression/runtime/glyph-screen.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { seedSettingsCard } from '@digi/regression/runtime/settings-record.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { afterAll, expect } from 'vitest';
import { seedStockPool } from './shot-support.ts';
import { storeSampleCard } from './store-sample-card.ts';
import { NOTE_SECONDS, PLOT, toneWav } from './wave-playhead.ts';

type Device = (typeof DEVICES)[number];

const shot = 'digikit/shot';
const debug = 'digikit/debug';
export const SHOT_TRACK = 3;
export const PAGE_KEY = 'SRC';
const samplePath = 'playhead-fixture';
const FOLDER = 'playheadproof';

/** A runtime rig whose card holds SHOT and the tone; its scratch directory goes with the describe block. Call it in one. */
export function waveRig(device: Device, label: string) {
  let dir: string | undefined;
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const stockPool = deviceProfile(device).storage?.samples === 'stock-rpc';
  const shotPack = pack(shot);
  const debugPack = pack(debug);
  const handle = runtimeRig(device, label, {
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
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  return handle;
}

/** Puts SHOT with its tone on its track and shows the wave page. Returns how the screen tells the overlay page and the wave page apart. */
export async function openWavePage(rt: TestRuntime, device: Device) {
  await setUpShot(rt, device);
  return showWavePage(rt);
}

/** After the boot, SHOT on its track with the tone in the pool; no page of it is drawn yet. */
export async function setUpShot(rt: TestRuntime, device: Device) {
  const { dk } = rt;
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
  // entries 0 and 1 both hold the tone: the second is the slot a step lock plays in wave-playhead.device.test.ts
  const stockPool = deviceProfile(device).storage?.samples === 'stock-rpc';
  const { taken, states } = stockPool ? await seedStockPool(rt, FOLDER, ['a', 'b'], toneWav(NOTE_SECONDS)) : { taken: [], states: [] };
  expect(taken, 'the pool entries take the tone').toEqual(stockPool ? [0, 0] : []);
  expect(states, 'the pool entries are ready').toEqual(stockPool ? [3, 3] : []);
}

/** Selects SHOT's track and shows its wave page. */
export async function showWavePage(rt: TestRuntime) {
  const { session, ui } = rt;
  // the machine page shows the overlay page or the wave page, whichever follows the page the track had; the page key moves on to the wave page, where the slot glyph is gone
  const overlay = (s: boolean[][]) => placeOf(s, 'play/slot', true) !== undefined;
  const waveDrawn = (s: boolean[][]) => s.slice(PLOT.y, PLOT.y + PLOT.h).filter((row) => row[PLOT.x + 40]).length >= 5;
  await ui.tap(`TRIG ${SHOT_TRACK}`, { until: { state: () => grid(session), done: (s) => overlay(s) || waveDrawn(s), what: 'TRIG shows a page of SHOT', withinMs: 10_000 } });
  if (overlay(await grid(session))) await ui.tap(PAGE_KEY, { until: { state: () => grid(session), done: (s) => !overlay(s), what: 'the page key moves to the wave page', withinMs: 10_000 } });
  return { overlay, waveDrawn };
}
