import fs from 'node:fs';
import path from 'node:path';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { pokeHalfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { soundObjectAddress } from '@digi/regression/runtime/machine-list.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { initTrackSounds } from '@digi/regression/runtime/sound-init.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { overlayRecords } from '@digi/regression/runtime/write-safety.ts';
import { readSectors } from '@digi/regression/runtime/card-record.ts';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { device, secondPageRig } from './second-page-rig.ts';

// The kit loader is the one way a run-time machine type could reach an analog track: every other one asks the firmware's permission (finding 240). The project file of this
// test has SHOT on an analog track, put there as an edited file would have it: the type byte is written into the sound and the firmware saves the project.

/** Tracks (1 based): SHOT on the first and last digital track, and the first analog one. */
const OURS = [1, 8];
const ANALOG = 9;
/** The machine type the firmware gives that track when a sound of it cannot be read (its default table, finding 240). */
const ANALOG_DEFAULT = 8;
/** A sound object: the parameter words and the type byte. */
const WORDS = 0x14;
const TYPE = 0xa2;
/** A stored project on the card: its first bytes, its kits and the sounds of a stored kit. */
const PROJECT = { head: 'beefbace0000000d', kits: 0x2e0200, kit: 0x1600, count: 128, sound: 0x2e, stride: 0x107, type: 0xac, tracks: 12, digital: 8 };

describeOn('st', 'a kit load on the Syntakt', () => {
  const { withShot, card } = secondPageRig('kit load');

  test('gives an analog track its stock sound where the file has a machine of ours', async () => {
    await withShot(OURS, async ({ rt, base, watch }) => {
      const sound = async (track: number) =>
        Buffer.from(await emulatorRead(rt.session)(await soundObjectAddress(rt, device, track), TYPE + 2));
      const poke = async (track: number, offset: number, value: number) =>
        pokeHalfword(rt.session, (await soundObjectAddress(rt, device, track)) + offset, value);
      const before = await sound(ANALOG);
      const ours = await Promise.all(OURS.map(sound));
      const type = ours[0]![TYPE]!;

      await poke(ANALOG, TYPE, (type << 8) | before[TYPE + 1]!);
      await poke(ANALOG, WORDS, 0x1234);
      await savePanelProject(rt);
      const overlay = path.join(rt.session.runDir, 'kit-load.overlay');
      /** The type bytes of the 12 sounds of every kit of every project copy the firmware wrote. */
      const stored = async () => {
        await rt.session.client.call('card.overlay', { path: overlay });
        const written = fs.readFileSync(overlay);
        const heads = [...overlayRecords(written)].filter((r) => r.data.subarray(0, 8).toString('hex') === PROJECT.head).map((r) => r.sector);
        expect(heads.length, 'the save wrote a project').toBeGreaterThan(0);
        return heads.flatMap((head) => {
          const blob = readSectors(card(), head, (PROJECT.kits + PROJECT.count * PROJECT.kit) / 512, written);
          return Array.from({ length: PROJECT.count }, (_, k) =>
            Array.from({ length: PROJECT.tracks }, (__, t) => blob[PROJECT.kits + k * PROJECT.kit + PROJECT.sound + t * PROJECT.stride + PROJECT.type]!),
          );
        });
      };
      const edited = (await stored()).filter((kit) => kit[ANALOG - 1] === type);
      expect(edited.length, 'the file to load has SHOT on the analog track').toBeGreaterThan(0);

      await loadPanelProject(rt);
      const loaded = await pollEmulated(rt.session, () => sound(ANALOG), (s) => s[TYPE] !== type, {
        emulatedMs: 4000,
        message: 'the load takes SHOT off the analog track',
      });
      expect(loaded[TYPE], 'the track has its stock machine').toBe(ANALOG_DEFAULT);
      expect(await Promise.all(OURS.map(sound)), 'the digital tracks keep SHOT and its values').toEqual(ours);

      // INIT TRACK SOUND keeps the machine and sets every value to its default; the LFO destination is moved first, so the init is seen to run
      await poke(ANALOG, WORDS + 2 * 4, 1);
      await initTrackSounds(rt, device, watch, base, [ANALOG]);
      expect(loaded.subarray(WORDS, TYPE).toString('hex'), 'the load gave the default values').toBe((await sound(ANALOG)).subarray(WORDS, TYPE).toString('hex'));

      await savePanelProject(rt);
      for (const kit of await stored()) expect(kit.slice(PROJECT.digital).filter((t) => t >= type), 'no analog track of the file has a machine of ours').toEqual([]);
    }, { initSounds: false });
  });
});
