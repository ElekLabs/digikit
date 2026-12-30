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
  note,
  inputTimes,
  instructions,
  matches,
  peak,
  play,
  recording,
  safe,
  sameChannels,
  sine,
  sineSample,
  smooth,
  squareAndNoise,
  stability,
  stereo,
  sweep,
  tail,
  tone,
  unrepeating,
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
    .set({ MODE: 2 })
    .move(module.parameter('tone'), jump('min', 'max'))
    .expect(...smooth(click().below('-30 dB'))),
  play(sine('440 Hz', 0.5))
    .set({ MODE: 2 })
    .for('1 s')
    .expect(
      tone('536 Hz', { level: 0.5, tolerance: 0.01 }).imageBelow('343 Hz', '-40 dB').from('200 ms'),
      peak({ max: 1 }),
      peak({ min: 0.45, max: 0.55 }).from('200 ms'),
      tone('100 Hz', { level: 0.5, tolerance: 0.01 }).steady({ level: 0.001, phase: 0.01 }),
    )
    .named('a fixed value'),
  play(recording('ref/in.f32'))
    .set({ TONE: 2 })
    .mix(0.5)
    .for('8 blocks')
    .next()
    .force({ TONE: 100 })
    .mix(0)
    .for('2 blocks')
    .next()
    .eachBlock('MODE', [0, 3])
    .expect(
      matches('ref/out.f32', { within: 0.001 }).from('1 blocks').until('8 blocks').on('left'),
      inputTimes(1, { within: 0 }),
      sameChannels(),
      instructions({ atMost: 100, of: 'idle' }),
    )
    .named('steps'),
  play(squareAndNoise(8))
    .for('1 blocks')
    .expect(peak({ max: 8 }))
    .named('noise'),
  play(unrepeating())
    .for('1 blocks')
    .expect(peak({ max: 1 }))
    .named('unrepeating'),
]);
