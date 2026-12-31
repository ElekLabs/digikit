import fs from 'node:fs';
import path from 'node:path';
import { trackSetup } from '@digi/dk-session';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';

import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { knobIndex, soundObjectAddress } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { repoRoot } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { distance } from './capture-distance.ts';
import { idealFrame, tones, type LoopNote } from './loop-ideal.ts';
import { RATE, captureNote, onset, trackApi, until } from './shot-support.ts';
import { storeSampleCard } from './store-sample-card.ts';
import { pcmWav } from './shot-signals.ts';

// A loop with a fade over a sample of five seconds, stereo and mono, at the sample's pitch and seven semitones up, for longer than six seconds each: the whole captured
// output against the ideal signal of the rule. Only the firmware shows that the pool a device loads, the DSP voice and the stock stages behind it carry such a note:
// the sample lies in the device's own memory, far longer than any plane of the SHARC rig.

const shot = 'digikit/shot';
const FRAMES = 5 * RATE;
const SECONDS = 6.5;
/** PLAY FWD.L with LOOP, LOOP in the middle, XFD the longest. */
const [PLAY, LOOP, XFD] = [7, 0x3f80, 0x7f00];
/** Left and right of the stereo sample, then the mono one: two tones each, none a divisor of a block. */
const SIGNALS = [tones(RATE, FRAMES, 311, 1013), tones(RATE, FRAMES, 419, 877), tones(RATE, FRAMES, 367, 941)] as const;

for (const device of ['dt2', 'dn2'] as const)
  describeOn(device, `SHOT loops a long sample on the ${device}`, () => {
    let dir: string | undefined;
    afterAll(() => {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
      handle.runtime.session.keepDiagnostics();
    });
    const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
    const stock = deviceProfile(device).storage?.samples === 'stock-rpc';
    const handle = runtimeRig(device, 'SHOT long loop', {
      lifecycle: 'fresh',
      image: { kind: 'daemon' },
      fresh: true,
      dsp: 'sharc',
      safety: { policy: 'off' },
      cards: {
        async cardImage() {
          const made = await storeSampleCard(device, {
            prefix: 'loop-long',
            name: 'unused',
            shotPack: pack(shot),
            debugPack: pack('digikit/debug'),
            extra: [pack('test/track-select'), ...(stock ? [pack('test/stock-pool')] : [])],
          });
          dir = made.dir;
          return made.card;
        },
      },
    }).fresh();

    test('a stereo and a mono sample keep to the ideal signal for over six seconds, at their pitch and above it', async () => {
      const rt = handle.runtime;
      const { dk, session } = rt;
      await expectRuntimeBoot(rt);
      const events = await rt.listen({ fromBoot: true });
      const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
      const setup = trackSetup(dk, events, { ready: { clock: rt.clock, withinMs: 30_000 }, runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() } });
      // the two samples into pool entries 0 (stereo) and 1 (mono)
      const sample = await Sample.create(Uint8Array.from(fs.readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
      const backend = openSamples(stock ? 'stock-rpc' : 'digikit', { session: dk, hashOf: (data) => sample.hash(data) });
      await backend.mkdir('looplong');
      const { select, settle } = trackApi(rt);
      const plane = (signal: (frame: number) => number) => Int16Array.from({ length: FRAMES }, (_, i) => Math.round(signal(i) * 32767));
      for (const [index, [name, planes]] of ([['stereo', [plane(SIGNALS[0]), plane(SIGNALS[1])]], ['mono', [plane(SIGNALS[2])]]] as const).entries()) {
        await backend.put('looplong', prepareUpload(sample, `${name}.wav`, pcmWav(RATE, [...planes])));
        expect(await select(`${stock ? '/' : ''}looplong/${name}`, index)).toBe(0);
        expect((await settle(index)).state, `${name} is ready`).toBe(3);
      }
      // the stock TUNE word is in semitones, the PITCH word of the Digitone II in 3/8 semitones; the word holds no exact seven of those, so the ideal takes the word's own pitch
      const unit = stock ? 256 : (256 * 8) / 3;
      const pitchWord = (semitones: number) => 0x4000 + Math.round(semitones * unit);
      // a track for each sample and pitch: its sound is written before its first note, which reads it
      const notes = [
        { track: 1, entry: 0, name: 'stereo', signals: [SIGNALS[0], SIGNALS[1]], semitones: 0 },
        { track: 2, entry: 0, name: 'stereo', signals: [SIGNALS[0], SIGNALS[1]], semitones: 7 },
        { track: 3, entry: 1, name: 'mono', signals: [SIGNALS[2], SIGNALS[2]], semitones: 0 },
        { track: 4, entry: 1, name: 'mono', signals: [SIGNALS[2], SIGNALS[2]], semitones: 7 },
      ] as const;
      for (const { track, entry, semitones } of notes) {
        await setup.setMachine(track - 1, assigned.args[1]!);
        const object = await soundObjectAddress(rt, device, track);
        const words = [
          [knobIndex(device, 5), PLAY << 8],
          // the Digitakt II keeps LOOP and XFD on words 29 and 30
          [stock ? 29 : knobIndex(device, 0), LOOP],
          [stock ? 30 : knobIndex(device, 3), XFD],
          [knobIndex(device, 1), entry << 8],
          [knobIndex(device, stock ? 0 : 6), pitchWord(semitones)],
        ] as const;
        for (const [index, value] of words) await session.client.call('mem.cf.write', { addr: object + 0x14 + 2 * index, hex: value.toString(16).padStart(4, '0') });
      }
      const artifacts = path.join(repoRoot(), 'out/shot-loop/long', device);
      fs.mkdirSync(artifacts, { recursive: true });
      const failures: string[] = [];
      for (const { track, name, signals, semitones } of notes) {
        const cap = await captureNote(rt, path.join(artifacts, `${name}-${semitones}.wav`), async (clock) => until(clock, (await clock()) + (SECONDS + 0.1) * RATE, 600_000), `TRIG ${track}`);
        const from = onset(cap, 0.002);
        for (const [side, got] of [cap.l, cap.r].entries()) {
          const note: LoopNote = { source: signals[side]!, frames: FRAMES, loop: LOOP, xfd: XFD, step: 2 ** ((pitchWord(semitones) - 0x4000) / unit / 12) };
          // the amp of the default sound of the Digitone II rises over the first half second
          const d = distance(got, from, SECONDS * RATE, (n) => idealFrame(note, n), { from: RATE / 2 });
          const line = `${device} ${name} +${semitones} ${side ? 'right' : 'left'}: worst 20 ms ${d.worst.toFixed(1)} dB at ${(d.at / RATE).toFixed(2)} s`;
          console.info(line);
          // at the sample's pitch a note is at -40 dB and lower and a seam one frame off at -17 to -24; above its pitch a note reaches -26 and such a seam can pass
          if (!(d.worst < (semitones ? -24 : -30))) failures.push(line);
        }
      }
      expect(failures, 'every 20 ms of every capture is as near to the ideal as its pitch allows').toEqual([]);
      expect((await session.faults()).length).toBe(0);
    });
  });
