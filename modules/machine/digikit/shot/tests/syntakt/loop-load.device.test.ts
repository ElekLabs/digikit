import fs from 'node:fs';
import { trackSetup, withViewObserver } from '@digi/dk-session';
import { deviceProfile, panelLedIndex } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { knobIndex, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { seedSettingsCard } from '@digi/regression/runtime/settings-record.ts';
import { initTrackSounds } from '@digi/regression/runtime/sound-init.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { afterAll, expect, test } from 'vitest';
import { loopLoad, writeLoop } from '../loop-load.ts';
import { AUDIBLE } from '../shot-support.ts';
import { storeSampleCard } from '../store-sample-card.ts';
import { toneWav } from '../wave-playhead.ts';

// Every digital track of the Syntakt plays SHOT in the fade of a loop at once. Only the running firmware shows that the peer's voices all render with no fault or stall
// and that a stock track beside them sounds as before. The emulator has no deadline for a block, so this is not a proof of time on the chip. The analog tracks are not
// touched.

const shot = 'digikit/shot';
const device = 'st' as const;
/** The digital tracks. */
const TRACKS = 8;
/** The track that keeps its stock machine while the others take SHOT. */
const STOCK = 1;

describeOn('st', 'SHOT on every digital track in the loop fade on the Syntakt', () => {
  const slots = deviceProfile(device).modules!.knobs!.param_slots!;
  const at = { play: knobIndex(device, slots[3]!), loop: knobIndex(device, slots[5]!), xfd: knobIndex(device, slots[6]!) };
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const handle = runtimeRig(device, 'SHOT loop load', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    // cold: the peer's voices are heard only through the DSP's own code
    dsp: 'cold',
    safety: { policy: 'off' },
    cards: {
      async cardImage() {
        const made = await storeSampleCard(device, { prefix: 'loop-load', name: 'loop-fixture', wav: toneWav(1), shotPack: pack(shot), debugPack: pack('digikit/debug') });
        dir = made.dir;
        seedSettingsCard(made.card, device, [[`${shot}/pool.0`, Buffer.from('loop-fixture').toString('hex')]]);
        return made.card;
      },
    },
  }).fresh();

  test('8 voices in the fade render without a fault, beside a stock track that sounds as before', async () => {
    const rt = handle.runtime;
    const { dk, session, ui } = rt;
    await expectRuntimeBoot(rt);
    const events = await rt.listen({ fromBoot: true });
    const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
    const setup = trackSetup(dk, events, { ready: { clock: rt.clock, withinMs: 30_000 }, runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() } });
    // the peer's audio path starts with the first transport run, and loads the pool then
    const playLed = async () => {
      const led = 2 * panelLedIndex(device, 'PLAY');
      return Number.parseInt((await session.leds()).leds.slice(led, led + 2), 16);
    };
    await ui.tap('PLAY', { holdMs: 40, until: { state: playLed, done: (v) => v !== 1, what: 'PLAY lit' } });
    const pool = await events.until('POOL_LOAD', undefined, { withinMs: 20_000 });
    await ui.tap('STOP', { holdMs: 40, until: { state: playLed, done: (v) => v === 1, what: 'PLAY dark' } });
    expect(pool.args[1]! | 0, 'the peer takes the sample').toBe(0);
    // known sounds: the factory project's carry random LFOs, on track 3 one that moves the SMP word
    await withViewObserver(dk, events, async (base, generation) => {
      await initTrackSounds(rt, device, viewWatch(dk, generation), base, [STOCK, 3]);
    });
    const loops = async (track: number) => {
      await setup.setMachine(track - 1, assigned.args[1]!);
      await writeLoop(rt, device, track, at);
    };
    const others = Array.from({ length: TRACKS }, (_, i) => i + 1).filter((track) => track !== STOCK);

    const load = await loopLoad(rt, device);
    const stockBefore = await load.alone('stock-before', STOCK);
    for (const track of others) await loops(track);
    const stockBeside = await load.alone('stock-beside', STOCK);
    // one load capture only: here a looped note rings on after its key, and a capture starts from silence
    await loops(STOCK);
    await load.together('eight', TRACKS);
    expect(stockBefore, 'the stock track is audible').toBeGreaterThan(AUDIBLE);
    expect(Math.abs(stockBeside / stockBefore - 1), 'the stock track sounds as before beside 7 SHOT tracks').toBeLessThan(0.02);
    for (const m of await dk.modules()) expect(m.faults, `${m.name} has no fault`).toBe(0);
  });
});
