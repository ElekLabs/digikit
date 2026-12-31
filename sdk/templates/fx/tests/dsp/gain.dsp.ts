// Replace this case with checks for the audible behavior of your own processing.
import { dspTest, inputTimes, play, unrepeating } from '@digi/dsp-test';

export default dspTest('Gain', () => [
  play(unrepeating())
    .set({ GAIN: 0.5 })
    .for('8 blocks')
    .expect(inputTimes(0.5))
    .named('GAIN 50 % halves the two channels'),
]);
