import { expect, test } from 'vitest';

import cases from '../../../sdk/gen/track-names.json' with { type: 'json' };
import { trackName } from '../src/track-name.ts';

test('trackName gives each track the name of the device model', () => {
  expect(cases.map(([number]) => [number, trackName(Number(number))])).toEqual(cases);
});
