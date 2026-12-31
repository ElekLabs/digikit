// The plucked string against its float32 model (pluck_ref.py; the tables in ref/), its tuning, cost and voice life.
import {
  differsFrom,
  dspTest,
  instructions,
  matches,
  note,
  peak,
  pitch,
  play,
  silence,
  strike,
  unchanged,
  voiceEnds,
  voiceOff,
} from '@digi/dsp-test';

export default dspTest('Pluck', ({ module }) => {
  const string = (at: string, values: [number, number, number, number, number], velocity = 100) => {
    const [TUNE, DECAY, PICK, BRIGHT, COLOR] = values;
    return play(note(at, { velocity })).set({ TUNE, DECAY, PICK, BRIGHT, COLOR });
  };
  // the model and the limits are of the voice of one device
  const mono = module.voice.channels === 1;
  const NO_MODEL = 'The model and the limits are of the voice with two channels.';
  const model = (name: string) => matches(`ref/model-${name}.f32`, { within: 2e-5 });

  return [
    play(note('C4'))
      .for('375 blocks')
      .next(note('G4'))
      .for('375 blocks')
      .expect(unchanged())
      .named('note 60 at the default parameters is pinned'),

    ...(
      [
        ['default', 'C4', 100, [64, 64, 0, 64, 0]],
        ['low', 'C3', 100, [64, 112, 32, 32, 48]],
        ['high-tuned', 'C6', 127, [66, 64, 0, 127, 127]],
        ['pick-max', 'A1', 100, [64, 16, 127, 0, 0]],
      ] as const
    ).map(([name, at, velocity, values]) =>
      string(at, [...values], velocity)
        .for('40 blocks')
        .expect(model(name), peak({ min: 0.05 }))
        .named(`the routine matches the model: ${name}`)
        .notRunIf(mono, NO_MODEL),
    ),

    // The corners of note and tune.
    ...(
      [
        ['note0', 'C-1', 0],
        ['low-tune', 'C4', 4],
        ['note100-high-tune', 'E7', 124],
        ['note127', 'G9', 127],
      ] as const
    ).map(([name, at, tune]) =>
      string(at, [tune, 64, 0, 64, 0])
        .for('8 blocks')
        .expect(model(name))
        .named(`the string stays finite and matches the model at the corner ${name}`)
        .notRunIf(mono, NO_MODEL),
    ),
    // a word that the knob cannot reach but modulation can
    play(note('G9', { velocity: 100 }))
      .set({ DECAY: 64, PICK: 0, BRIGHT: 64, COLOR: 0 })
      .force({ TUNE: 65535 / 256 })
      .for('8 blocks')
      .expect(model('note127-max-word'))
      .named('the string stays finite and matches the model at the corner note127-max-word')
      .notRunIf(mono, NO_MODEL),

    string('C3', [64, 64, 0, 64, 0])
      .for('2 blocks')
      .expect(instructions({ atMost: 59999, of: 'first' }), instructions({ atMost: 2199, of: 'steady' }))
      .named('instruction counts per block')
      .notRunIf(mono, NO_MODEL),
    string('C3', [64, 64, 0, 64, 0])
      .for('2 blocks')
      .next(voiceOff())
      .for('1 blocks')
      .expect(instructions({ atMost: 749, of: 'idle' }))
      .named('an idle voice costs little')
      .notRunIf(mono, NO_MODEL),

    string('C6', [64, 0, 0, 0, 0])
      .for('1500 blocks')
      .next(voiceOff())
      .for('1 blocks')
      .expect(voiceEnds({ after: '5 blocks', by: '1499 blocks' }), silence().from('1500 blocks'))
      .named('the voice ends when it is quiet and clears its flags')
      .notRunIf(mono, NO_MODEL),

    string('C4', [64, 64, 0, 64, 0])
      .for('6 blocks')
      .next(strike())
      .for('1 blocks')
      .expect(peak({ min: 0.05 }).from('6 blocks'), differsFrom('0 blocks').from('6 blocks'))
      .named('a new note restarts the string')
      .notRunIf(mono, NO_MODEL),

    // The phase slope of the first partial after four periods.
    ...(
      [
        [24, 'C1', 1839],
        [36, 'C2', 922],
        [48, 'C3', 463],
        [60, 'C4', 234],
        [72, 'C5', 119],
        [84, 'C6', 104],
        [96, 'C7', 104],
        [100, 'E7', 104],
      ] as const
    ).map(([number, at, blocks]) =>
      string(at, [64, 127, 0, 127, 112])
        .for(`${blocks} blocks`)
        .expect(pitch(at, { within: '1.5 cent' }).firstPartial({ after: '4 periods' }))
        .named(`the string is in tune: note ${number}`)
        .notRunIf(mono, NO_MODEL),
    ),
  ];
});
