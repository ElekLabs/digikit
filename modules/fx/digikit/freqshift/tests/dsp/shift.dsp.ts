// The frequency shifter against its float32 model (freqshift_ref.py; the tables in ref/) and by the tones it moves.
import {
  dspTest,
  instructions,
  matches,
  peak,
  play,
  recording,
  sameChannels,
  sine,
  squareAndNoise,
  tone,
  unrepeating,
} from '@digi/dsp-test';

/** The shift in Hz of a SHIFT value, as the model maps it. */
const hz = (shift: number) => Math.sign(shift) * 0.63 * (2 ** (Math.abs(shift) / 5.5) - 1);
/** The SHIFT value of a shift in Hz: the inverse of `hz`. */
const shiftFor = (by: number) => Math.sign(by) * 5.5 * Math.log2(Math.abs(by) / 0.63 + 1);
/** 1000 Hz plus the oscillator of SHIFT 33.3, which advances by 3690415 of 2^32 in a sample. */
const SHIFTED = `${1000 + (48000 * 3690415) / 2 ** 32} Hz`;

export default dspTest('Shift', () => {
  const carrier = sine('1000 Hz', 0.5);
  const up80 = shiftFor(80);
  const table = (name: string) => matches(`ref/${name}.f32`, { within: 2e-7 });

  return [
    // The routine matches the model.
    ...(
      [
        [0, '0'],
        [1, '1'],
        [20, '20'],
        [40, '40'],
        [-40, 'neg40'],
        [63, '63'],
        [-64, 'neg64'],
        [2e-6, 'tiny'],
      ] as const
    ).map(([value, model]) =>
      play(recording('ref/mixed-in-3.f32'))
        .set({ SHIFT: value })
        .for('36 blocks')
        .expect(table(`model-v${model}`))
        .named(`matches the model at shift ${value}`),
    ),
    [5, -20, 40, 63, -64, 0.5, -0.5, 33, 0]
      .reduce(
        (run, value) => run.next().set({ SHIFT: value }).for('5 blocks'),
        play(recording('ref/mixed-in-5.f32')).set({ SHIFT: 0 }).for('5 blocks'),
      )
      .expect(table('model-moving'))
      .named('matches the model while the shift moves'),

    // A tone moves by the shift; the image is 40 dB down.
    ...[100, -100, 2000].map((by) =>
      play(carrier)
        // 2000 Hz is a SHIFT just over the end of the knob
        .force({ SHIFT: shiftFor(by) })
        .for('200 blocks')
        .expect(
          tone(`${1000 + by} Hz`, { level: 0.5, tolerance: 0.005 })
            .imageBelow(`${Math.abs(1000 - by)} Hz`, '-40 dB')
            .from('40 blocks'),
        )
        .named(`moves a tone by ${by} Hz`),
    ),
    ...['1000 Hz', '12000 Hz'].map((frequency) =>
      play(sine(frequency, 0.5))
        .set({ SHIFT: 0 })
        .for('120 blocks')
        .expect(tone(frequency, { level: 0.5, tolerance: 0.001 }).from('40 blocks'))
        .named(`keeps the level of ${frequency} at shift 0`),
    ),

    // The output stays below the level limit of the routine (7.9).
    ...(
      [
        [1, 30, undefined],
        [8, -45, 3],
        [8, 0, 3],
      ] as const
    ).map(([level, value, least]) =>
      play(squareAndNoise(level))
        .set({ SHIFT: value })
        .for('150 blocks')
        .expect(peak({ min: least, max: 7.900000095367432 }))
        .named(`stays below the limit at input ${level}, shift ${value}`),
    ),

    play(unrepeating())
      .set({ SHIFT: 25 })
      .for('6 blocks')
      // core/fx around one call is about 680 instructions, the knob smoother of a row at rest included
      .expect(instructions({ atMost: 4880, of: 'idle' }))
      .named('costs no more than 4880 instructions a block'),

    play(carrier)
      .set({ SHIFT: 33.3 })
      .for('1500 blocks')
      .expect(
        tone(SHIFTED, { level: 0.5, tolerance: 0.002 }).steady({ level: 1e-4, phase: 1e-3 }),
        peak({ max: 0.8 }),
      )
      .named('does not drift in 1 s'),

    play(sine('440 Hz', 0.5))
      .set({ SHIFT: 40 })
      .for('1500 blocks')
      .expect(
        tone(`${440 + hz(40)} Hz`, { level: 0.5, tolerance: 0.0025 })
          .imageBelow(`${440 - hz(40)} Hz`, '-40 dB')
          .from('300 blocks'),
        peak({ min: 0.45, max: 0.55 }).from('300 blocks'),
        peak({ max: 1 }),
      )
      .named('moves 440 Hz up at shift 40'),
    play(sine('440 Hz', 0.5))
      .set({ SHIFT: -40 })
      .for('1500 blocks')
      .expect(
        tone(`${440 - hz(40)} Hz`, { level: 0.5, tolerance: 0.0025 })
          .imageBelow(`${440 + hz(40)} Hz`, '-40 dB')
          .from('300 blocks'),
        peak({ max: 1 }),
      )
      .named('moves 440 Hz down at shift -40'),
    play(sine('440 Hz', 0.5))
      .set({ SHIFT: 0 })
      .for('1500 blocks')
      .expect(tone('440 Hz', { level: 0.5, tolerance: 0.0025 }).from('300 blocks'))
      .named('keeps 440 Hz at shift 0'),

    play(carrier)
      .set({ SHIFT: up80, SPREAD: 8 })
      .for('1600 blocks')
      .expect(
        tone('1088 Hz', { level: 0.5, tolerance: 0.0025 }).imageBelow('912 Hz', '-40 dB').from('100 blocks').on('left'),
        tone('1072 Hz', { level: 0.5, tolerance: 0.0025 }).imageBelow('928 Hz', '-40 dB').from('100 blocks').on('right'),
      )
      .named('full spread adds and subtracts 8 Hz'),

    play(carrier)
      .set({ SHIFT: up80, SPREAD: 8 })
      .for('48 blocks')
      .next()
      .set({ SPREAD: 0 })
      .for('4800 blocks')
      .expect(
        tone('1080 Hz', { level: 0.5, tolerance: 0.0025 }).from('4448 blocks').until('4848 blocks'),
        sameChannels().from('4448 blocks'),
      )
      .named('spread 0 makes the two channels equal again'),

    play(carrier)
      .set({ SHIFT: up80, SPREAD: 0, DRIFT: 4, RATE: 0.03125 })
      .for('3000 blocks')
      .next()
      .set({ RATE: 0.125 })
      .for('2250 blocks')
      .next()
      .set({ DRIFT: 0 })
      .for('500 blocks')
      .expect(
        tone('1084 Hz', { level: 0.5, tolerance: 0.003 }).from('4930 blocks').until('5250 blocks').on('left'),
        tone('1080 Hz', { level: 0.5, tolerance: 0.003 }).from('5350 blocks').until('5750 blocks').on('right'),
      )
      .named('drift reaches the peak and parks at zero'),
  ];
});
