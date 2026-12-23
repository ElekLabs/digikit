import path from 'node:path';
import { expect, test } from 'vitest';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { capture } from '@digi/regression/runtime/note-capture.ts';
import { peak } from '@digi/signal';
import { readFloatWav } from '@digi/regression/runtime/pcm-files.ts';
import { introNow } from '@digi/regression/runtime/intro-frame.ts';
import { IB } from './introblank-support.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  dsp: 'sharc',
  modules: ['test/sine', 'core/services/machines'],
  incidental: [
    {
      module: 'core/services/machines',
      reason: 'loaded as the machine host the fixtures need; the machines service is not exercised here',
    },
  ],
  plusdrive: true,
});

/** core/introblank, the boot after the early end of the intro: the one test that reads DSP output (the PCM tap), so it keeps the SHARC (introblank.device.test.ts runs on link). */

const BLACK = Buffer.alloc(1024);

/** A note of the sine machine reaches the PCM tap: the DSP runs and the machine list is complete. */
async function playsANote(h: CardRig) {
  const sine = h.mod('test/sine', 'sine');
  await h.load('note', { modules: [sine], selection: [sine.name] });
  const info = await bootInfoLoaded(h.session, h.plan);
  expect(info).toMatchObject({ safe: 0, loaded: 1, uiReached: 1 });
  expect((await introNow(h.session)).equals(BLACK), 'black: the adapter ended the intro').toBe(true);
  const status = await h.session.status();
  expect(status.dsp).toBe('sharc');
  expect(status.audio?.halted ?? false).toBeFalsy();
  // the first SRC list after a boot may not take (the project round trip tries the list position up to four times): same position twice, then its neighbours
  let best = 0;
  let tries = 0;
  for (const hint of [undefined, undefined, 6, 8]) {
    const wav = path.join(h.artifacts, `note-${tries++}.wav`);
    await capture(h.runtime, wav, hint);
    best = peak(readFloatWav(wav));
    if (best > 0.01) break;
  }
  console.log(`INTROBLANK ${h.device} adapter note peak=${best} tries=${tries}`);
  expect(best, 'the machine makes sound').toBeGreaterThan(0.01);
}

cardRigs('introblank note', { dsp: 'sharc', relaxFs: true, roots: IB, symbols: CARD_SYMBOLS }, (h) => {
  test(
    'after the early end the boot is complete: a note plays and the DSP runs',
    () => playsANote(h),
  );
});
