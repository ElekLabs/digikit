// The test sine: pitch, level, retrigger and end of a voice.
import { dspTest, note, peak, pitch, play, repeats, silence, strike } from '@digi/dsp-test';

export default dspTest('Sine', ({ module }) => {
  const sine = (at: string, level = 127) => play(note(at)).set({ LEVEL: level });

  return [
    ...(
      [
        [12, 'C0', 386],
        [36, 'C2', 101],
        [60, 'C4', 101],
        [69, 'A4', 101],
        [84, 'C6', 101],
        [108, 'C8', 101],
        [127, 'G9', 101],
      ] as const
    ).map(([number, at, blocks]) =>
      sine(at)
        .for(`${blocks} blocks`)
        .expect(pitch(at, { within: '1 cent' }), peak({ min: 0.35, max: 0.4 }))
        .named(`follows note ${number} within a cent`),
    ),

    sine('C4')
      .set(module.voice.channels === 1 ? {} : { TUNE: 65 })
      .for('101 blocks')
      .expect(pitch('C#4', { within: '1 cent' }))
      .named('tune shifts the pitch by semitones')
      .notRunIf(module.voice.channels === 1, 'The device has no TUNE knob.'),

    // 100 / 127 * 0.5 = 0.3937 at full level: a ratio of 0.5 within 0.01 is 0.1929 to 0.2008
    sine('C4', 63.5)
      .for('101 blocks')
      .expect(peak({ min: 0.1929, max: 0.2008 }))
      .named('level 0x3F80 halves the amplitude'),
    sine('C4')
      .for('101 blocks')
      .expect(peak({ min: 0.3937, max: 0.3938 }))
      .named('full level peak'),

    sine('C4')
      .for('2 blocks')
      .next()
      .for('10 blocks')
      .next(strike())
      .for('2 blocks')
      .expect(repeats('0 blocks').from('12 blocks'))
      .named('a retrigger restarts the oscillator'),

    // 96,000 samples: DK_DONE, then silence
    sine('C4')
      .for('3014 blocks')
      .expect(silence().from('3013 blocks'))
      .named('the voice ends after two seconds'),
  ];
});
