// The gain law of the fixture: the output is the input times 1 + BIAS / 64.
import { dspTest, inputTimes, peak, play, unrepeating } from '@digi/dsp-test';

/** Every value that the firmware can write: it lands near its target, so not only on whole values. */
const everyBias = Array.from({ length: 2033 }, (_, i) => -64 + i / 16);

export default dspTest('Law', () => [
  ...[-64, -20.5, 0, 63].map((bias) =>
    play(unrepeating())
      .set({ BIAS: bias })
      .for('8 blocks')
      .expect(inputTimes(1 + bias / 64))
      .named(`BIAS ${bias} multiplies the input by ${1 + bias / 64}`),
  ),
  play(unrepeating())
    .eachBlock('BIAS', everyBias)
    .expect(peak({ max: 2 }))
    .named('every BIAS in steps of 1/16 gives a sound output'),
]);
