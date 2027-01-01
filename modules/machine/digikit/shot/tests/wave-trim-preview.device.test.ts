import { portAnchorAddress, deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { DEVICES } from '@digi/regression/runtime/devices.ts';
import { tap, wait } from '@digi/regression/runtime/stepped-panel.ts';
import { expectCursorAsStock, playheadWord, trimPreview, type TrimPreview } from '@digi/regression/runtime/trim-preview.ts';
import { word } from '@digi/test-support';
import { usesRealDspFor } from '@digi/test-support/device';
import { describe, expect, test } from 'vitest';
import { SHOT_TRACK, setUpShot, showWavePage, waveRig } from './wave-page.ts';
import { NOTE_SECONDS } from './wave-playhead.ts';

usesRealDspFor('the trim screen shows the position that the DSP writes into the word a wave page also uses');

// The word that carries SHOT's playhead (+0x08 of the DSP's reply record) is on the Digitakt II the position of the preview in the recorder's trim
// screen (docs/findings/257). The preview before any wave page was drawn is the reference: with no track selected the DSP leaves the word to stock
// (core/dsp-link's reply-record test holds that preview to the stock image's). Then, with a SHOT voice sounding on the wave page, the recorder is
// opened, and a recording previewed: the word is where stock's preview before ended, the screen and the moving cursor are the reference's. The note is over when the recording starts, so
// that all runs record the same. The same once more after leaving the wave page by another parameter page of the track, where the track stays
// selected until the recorder opens.

const AFTER_KEY_MS = 300;
/** Longer than the note: the recording is made after it ended. */
const NOTE_OVER_MS = 1000 * (NOTE_SECONDS + 1);

for (const device of DEVICES.filter((d) => deviceProfile(d).storage?.samples === 'stock-rpc'))
  describe(`the trim screen after SHOT's wave page on the ${device}`, () => {
    const handle = waveRig(device, 'SHOT wave page and trim preview');
    const lit = portAnchorAddress(device, '1.17', 'cf.link.site.reply_copy_lit');

    test('the preview is as with no wave page ever drawn, from the wave page and from another parameter page', async () => {
      const rt = handle.runtime;
      const { session } = rt;
      await setUpShot(rt, device);
      const record = await word(session, lit);
      const paused = (on: boolean) => session.client.call('run.mode', { mode: on ? 'paused' : 'free' });
      const preview = () => trimPreview(session, record, NOTE_OVER_MS);

      await paused(true);
      const before = await preview();
      expect(before.word, 'no preview yet and no track selected: stock\'s word is 0').toBe(0);
      await paused(false);
      await showWavePage(rt);
      await paused(true);

      /** A note of SHOT: it sounds for seconds, so the recorder opens while it sounds and publishes. */
      const sound = async () => {
        await tap(session, `TRIG ${SHOT_TRACK}`, AFTER_KEY_MS);
        const published = await playheadWord(session, record);
        expect(published >>> 31, `a voice of the selected track publishes (word ${published.toString(16)})`).toBe(1);
      };
      /** The preview after one that ended at `earlier`: nothing of ours is in the word, and the screen and the cursor are the reference's. */
      const expectStocks = (ours: TrimPreview, earlier: number) => {
        expect(ours.word.toString(16), 'the word on the trim screen is where the preview before ended').toBe(earlier.toString(16));
        expect(ours.screen, 'the recording\'s waveform and times').toEqual(before.screen);
        expectCursorAsStock(ours.cursor, before.cursor);
      };

      await sound();
      const fromWavePage = await preview();
      expectStocks(fromWavePage, before.end);

      // another page of the track: the wave page is not drawn, and the voice still publishes, since the machines service still follows the track
      await tap(session, 'AMP', AFTER_KEY_MS);
      await wait(session, AFTER_KEY_MS);
      await sound();
      expectStocks(await preview(), fromWavePage.end);
      await session.expectNoFault(`trim preview after the wave page on the ${device}`);
    });
  });
