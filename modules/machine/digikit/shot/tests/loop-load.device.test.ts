import fs from 'node:fs';
import { trackSetup } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { knobIndex } from '@digi/regression/runtime/machine-list.ts';
import { seedSettingsCard } from '@digi/regression/runtime/settings-record.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { resolveInputs } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { expectSameStock, loadStockSample, loopLoad, writeLoop } from './loop-load.ts';
import { storeSampleCard } from './store-sample-card.ts';
import { toneWav } from './wave-playhead.ts';

// Every track plays SHOT in the fade of a loop at once. Only the running firmware shows that all voices render with no fault and no stall of the DSP and that a stock track beside them sounds as before. The emulator has no deadline for a block, so this is not a proof of time on the chip.

const shot = 'digikit/shot';
const TRACKS = 16;
for (const device of ['dt2', 'dn2'] as const)
  describeOn(device, `SHOT on every track in the loop fade on the ${device}`, () => {
    let dir: string | undefined;
    afterAll(() => {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
      handle.runtime.session.keepDiagnostics();
    });
    const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
    const stock = deviceProfile(device).storage?.samples === 'stock-rpc';
    const handle = runtimeRig(device, 'SHOT loop load', {
      lifecycle: 'fresh',
      image: { kind: 'daemon' },
      fresh: true,
      dsp: 'sharc',
      safety: { policy: 'off' },
      cards: {
        async cardImage() {
          const made = await storeSampleCard(device, {
            prefix: 'loop-load',
            name: 'loop-fixture',
            shotPack: pack(shot),
            debugPack: pack('digikit/debug'),
            wav: toneWav(1),
            extra: stock ? [pack('test/track-select'), pack('test/stock-pool')] : [],
            syx: resolveInputs(device, FIRMWARE[device]).syx,
          });
          dir = made.dir;
          if (!stock) seedSettingsCard(made.card, device, [[`${shot}/pool.0`, Buffer.from('loop-fixture').toString('hex')]]);
          return made.card;
        },
      },
    }).fresh();

    test('16 voices in the fade render without a fault, beside a stock track that sounds as before', async () => {
      const rt = handle.runtime;
      const { dk } = rt;
      await expectRuntimeBoot(rt);
      const events = await rt.listen({ fromBoot: true });
      const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
      const setup = trackSetup(dk, events, { ready: { clock: rt.clock, withinMs: 30_000 }, runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() } });
      if (stock) await loadStockSample(rt, toneWav(1));
      /** Gives SHOT to a track and writes its loop into the sound. */
      const loops = async (track: number) => {
        await setup.setMachine(track - 1, assigned.args[1]!);
        await writeLoop(rt, device, track, { play: knobIndex(device, 5), loop: device === 'dt2' ? 29 : knobIndex(device, 0), xfd: device === 'dt2' ? 30 : knobIndex(device, 3) });
      };
      const load = await loopLoad(rt, device);
      // The stock track is heard only where its default machine needs no sample; the Digitakt II's stock track is proven in loop-words (its sample words in the frame).
      const stockBefore = stock ? undefined : await load.alone('stock-before', TRACKS);
      for (let track = 1; track < TRACKS; track++) await loops(track);
      const stockBeside = stock ? undefined : await load.alone('stock-beside', TRACKS);
      await load.together('fifteen', TRACKS - 1);
      await loops(TRACKS);
      await load.together('sixteen', TRACKS);
      if (stockBefore !== undefined && stockBeside !== undefined) expectSameStock(stockBefore, stockBeside);
      for (const m of await dk.modules()) expect(m.faults, `${m.name} has no fault`).toBe(0);
    });
  });
