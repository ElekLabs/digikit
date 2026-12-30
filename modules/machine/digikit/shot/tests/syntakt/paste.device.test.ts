import { describeOn } from '@digi/regression/runtime/devices.ts';
import { machineListFacts, type MachineListState } from '@digi/test-support';
import { openMachineList, soundObjectAddress, viewChanged } from '@digi/regression/runtime/machine-list.ts';
import { initTrackSounds } from '@digi/regression/runtime/sound-init.ts';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { device, secondPageRig } from './second-page-rig.ts';

// The sound paste onto a MIDI track copies the whole sound, its machine type too, and asks the firmware's permission for neither (finding 240): on an analog track that is a way
// for a machine of ours to arrive. Only the running firmware shows which of its paste paths the panel keys reach.

/** Tracks (1 based): SHOT on the first and last digital track, two analog ones. */
const OURS = [1, 8];
const ANALOG = 9;
const STOCK = 10;
const MIDI = 35;
/** The machine type the firmware's default sound has on the first analog track (finding 240). */
const ANALOG_DEFAULT = 8;
/** A sound object: the parameter words and the type byte. */
const WORDS = 0x14;
const TYPE = 0xa2;
describeOn('st', 'a sound pasted onto an analog track on the Syntakt', () => {
  const { withShot } = secondPageRig('sound paste');

  test('gives the track its stock sound where the clipboard has a machine of ours, and a stock sound as stock does', async () => {
    await withShot(OURS, async ({ rt, base, watch }) => {
      const facts = machineListFacts(device)!;
      const sound = async (track: number) =>
        Buffer.from(await emulatorRead(rt.session)(await soundObjectAddress(rt, device, track), TYPE + 2));
      const values = (s: Buffer) => s.subarray(WORDS, TYPE + 1).toString('hex');
      /** Select `track`: its machine list opens on it only when it is the selected track. */
      const select = async (track: number) => (await openMachineList(rt, watch, track - 1, facts)).cancel();
      /** Copy the sound of `source`, make the first analog track a MIDI track, and paste there. Returns the track's sound once the paste's key handler has returned. */
      const paste = async (source: number) => {
        await select(source);
        // the chord's view (the track selection) has closed: the firmware took the copy and the release of TRK
        await rt.ui.tap('RECORD', { held: 'TRK', until: viewChanged(watch, (c) => c.view === base.object) });
        // MIDI is the list's last row, after a row the cursor skips, so the steps are read back by the type and not by the row number
        const list = await openMachineList(rt, watch, ANALOG - 1, facts);
        for (let at = await list.state(); at.type !== MIDI; at = await list.state()) {
          await rt.ui.tap(facts.nextKey, {
            until: { state: list.state, done: (s: MachineListState) => s.selected > at.selected, what: 'the cursor moves down', withinMs: 5000 },
          });
        }
        await list.confirm();
        expect((await sound(ANALOG))[TYPE], 'the track is a MIDI track').toBe(MIDI);
        await rt.ui.tap('STOP', {
          held: 'TRK',
          until: { state: () => sound(ANALOG), done: (s: Buffer) => s[TYPE] !== MIDI, what: 'the paste gives the MIDI track a sound', withinMs: 10_000 },
        });
        // the list opens only after the UI task has finished the paste's key
        await (await openMachineList(rt, watch, ANALOG - 1, facts)).cancel();
        return sound(ANALOG);
      };
      const ours = await Promise.all(OURS.map(sound));
      const type = ours[0]![TYPE]!;

      const stock = await sound(STOCK);
      expect(values(await paste(STOCK)), 'a stock sound arrives whole').toBe(values(stock));

      const pasted = await paste(OURS[0]!);
      expect(pasted[TYPE], `the track has its stock machine, not SHOT (${type})`).toBe(ANALOG_DEFAULT);
      expect(await Promise.all(OURS.map(sound)), 'the digital tracks keep SHOT and its values').toEqual(ours);

      // INIT TRACK SOUND keeps the machine and sets every value to its default
      await initTrackSounds(rt, device, watch, base, [ANALOG]);
      expect(pasted.subarray(WORDS, TYPE).toString('hex'), 'the paste gave the default values').toBe(
        (await sound(ANALOG)).subarray(WORDS, TYPE).toString('hex'),
      );
    }, { initSounds: false });
  });
});
