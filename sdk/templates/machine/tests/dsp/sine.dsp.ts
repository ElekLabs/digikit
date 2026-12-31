// Replace this case with checks for the pitch, level or envelope of your own voice.
import { dspTest, note, peak, pitch, play } from '@digi/dsp-test';

export default dspTest('Sine', () => [
  play(note('A4'))
    .set({ LEVEL: 127 })
    .for('32 blocks')
    // full LEVEL gives a peak of 0.5 * 100 / 127, about 0.394
    .expect(pitch('A4', { within: '1 cent' }), peak({ min: 0.38, max: 0.41 }))
    .named('A4 plays a sine at the expected pitch and level'),
]);
