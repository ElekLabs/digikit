// The gain law of the fixture: the output is the input times the knob.
import { dspTest, peak, play, sine } from '@digi/dsp-test';

export default dspTest('Gain', ({ module }) => [
  play(sine('440 Hz', 0.5))
    .set(module.parameter('GAIN'), 1)
    .for('100 ms')
    .expect(peak({ min: 0.49, max: 0.51 }).from('20 ms'))
    .named('gain 1 keeps the level'),
]);
