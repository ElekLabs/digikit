import { expect, test } from 'vitest';

import cases from '../../../sdk/gen/track-names.json' with { type: 'json' };
import { trackName } from '../src/track-name.ts';

test('trackName gives each track the name of the device model', () => {
  // each case: the device's tracks with a sound (the number of its FX track), a track number, its name
  expect(cases.map(([tracks, number]) => [tracks, number, trackName(Number(number), Number(tracks))])).toEqual(cases);
});
