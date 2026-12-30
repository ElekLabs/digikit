// The case "a sine at 440 Hz moves up by the shift of 40" of tests/rig/freqshift.toml.
import { dspTest, noClip, peak, play, sine, tone } from '@digi/dsp-test';

export default dspTest('Shift', ({ module }) => [
  play(sine('440 Hz', 0.5))
    .set(module.parameter('SHIFT'), 40)
    .for('1 s')
    .expect(
      tone('536.79035 Hz', { level: 0.5, tolerance: 0.0025 })
        .imageBelow('343.20965 Hz', '-40 dB')
        .from('200 ms'),
      noClip(1.0),
      peak({ min: 0.45, max: 0.55 }).from('200 ms'),
    )
    .named('a sine at 440 Hz moves up by the shift of 40'),
]);
