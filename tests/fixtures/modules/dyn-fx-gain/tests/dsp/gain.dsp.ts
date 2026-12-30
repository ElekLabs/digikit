// The gain law of the fixture: the output is the input times the knob. One case of each kind.
import {
  check,
  chord,
  clean,
  clipping,
  dropout,
  dspTest,
  jump,
  peak,
  play,
  sine,
} from '@digi/dsp-test';

export default dspTest('Gain', ({ module }) => [
  play(sine('440 Hz', 0.5))
    .set(module.parameter('GAIN'), 1)
    .for('100 ms')
    .expect(peak({ min: 0.49, max: 0.51 }).from('20 ms'))
    .named('gain 1 keeps the level'),
  play(chord())
    .move(module.parameter('GAIN'), jump('mid', 'max'))
    .expect(...clean(dropout().atLeast('-20 dB'))),
  check(module).expect(...clean(clipping().atMost(0))),
]);
