// One test with every kind of case, movement, sound and check: its plan is the fixture that Rust reads too.
import {
  check,
  chord,
  clean,
  click,
  clipping,
  conformance,
  correlation,
  dc,
  dropout,
  dspTest,
  jump,
  noClip,
  note,
  peak,
  play,
  safe,
  sine,
  sineSample,
  smooth,
  stability,
  stereo,
  sweep,
  tail,
  tone,
  wiggle,
  zipper,
  type Declaration,
} from '../src/index.ts';

export const declared: Declaration = {
  module: 'test/all',
  device: 'dn2',
  kind: 'effect',
  playsSamples: false,
  parameters: [
    { name: 'Tone', short: 'TONE', min: -64, max: 63, default: 1, stepped: false, pitch: false },
    { name: 'MODE', min: 0, max: 3, default: 0, stepped: true, pitch: false },
  ],
};

export default dspTest('All', ({ module }) => [
  check(module).expect(
    ...safe(conformance().atMost(0)),
    ...clean(
      clipping().atMost(0),
      dc().below('-50 dBFS').orShareUnder('10 %'),
      tail().atMost('5 s'),
      stability().atMost('+6 dB'),
      stereo().atMost('+3 dB'),
      correlation().atLeast(-0.5),
    ),
  ),
  play(sine('220 Hz', '-12 dBFS'), chord(), note('A2'), sineSample('219 Hz'))
    .move(module.parameter('tone'), sweep('min', 'max', '2 s'), jump('max', 'min'), wiggle('8 Hz', '1 s'))
    .expect(
      ...clean(dropout().atLeast('-20 dB')),
      ...smooth(
        click().below('-30 dB').provisional().noReference('START').except('test/all', 'on purpose', 'MODE'),
        zipper().below('-60 dB').except('test/all', 'on purpose'),
      ),
    ),
  play(chord())
    .set(module.parameter('MODE'), 2)
    .move(module.parameter('tone'), jump('min', 'max'))
    .expect(...smooth(click().below('-30 dB'))),
  play(sine('440 Hz', 0.5))
    .set(module.parameter('MODE'), 2)
    .for('1 s')
    .expect(
      tone('536 Hz', { level: 0.5, tolerance: 0.01 }).imageBelow('343 Hz', '-40 dB').from('200 ms'),
      noClip(),
      peak({ min: 0.45, max: 0.55 }).from('200 ms'),
    )
    .named('a fixed value'),
]);
