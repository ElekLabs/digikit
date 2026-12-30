// What a note of SHOT sounds like: its pitch as a frequency, the end of the sample, the level, and a voice that plays a
// second note. The tables and samples are made by rig_refs_playback.py.
import { dspTest, level, matches, note, peak, pcm, pitch, play, silence, tone, voiceEnds } from '@digi/dsp-test';
import { OTHER, OTHER_MONO, PAIR, TONE, shot } from './voice.ts';

export default dspTest('Playback', ({ module }) => {
  const { semitones, play: voice, stereo } = shot(module);
  const DC = pcm('ref/gen-dc8192-200.i16', { frames: 200 });
  const MARKER = pcm('ref/gen-marker-256.i16', { frames: 256 });
  // a sample of 750 Hz at its played note
  const hz = (semitone: number) => `${750 * 2 ** (semitone / 12)} Hz`;
  const AT_MOST = 0.10113511440753936;

  return [
    ...(
      [
        ['note+12', 'C5', 0, 12, 98],
        ['note-12', 'C3', 0, -12, 398],
        ['note+7', 'G4', 0, 7, 131],
        ['note-7', 'F3', 0, -7, 297],
        ['fine+0.25 semitone', 'C4', 0.25, 0.25, 195],
        ['fine-0.5 semitone', 'C4', -0.5, -0.5, 203],
        ['note+7 with fine-0.5 semitone', 'G4', -0.5, 6.5, 135],
      ] as const
    ).map(([name, at, fine, heard, blocks]) =>
      voice(TONE, { at, knobs: { PITCH: semitones(fine) } })
        .for(`${blocks} blocks`)
        .expect(pitch(hz(heard), { within: '0.5 cent' }).from('2 blocks'))
        .named(`pitch is a frequency ratio: ${name}`),
    ),

    // The frames after the sample hold a marker, which the voice must not read.
    ...(
      [
        ['note+12', 'C5', 0, 7, 5],
        ['note+7', 'G4', 0, 8, 6],
        ['note+24', 'C6', 0, 5, 3],
        ['fine+0.25 semitone', 'C4', 0.25, 10, 8],
        ['fine+0.75 semitone', 'C4', 0.75, 10, 8],
      ] as const
    ).map(([name, at, fine, blocks, end]) =>
      voice(DC, { at, followedBy: MARKER, knobs: { PITCH: semitones(fine) } })
        .for(`${blocks} blocks`)
        .expect(
          peak({ max: AT_MOST }).on('both'),
          silence().from(`${end} blocks`).on('both'),
          ...stereo(voiceEnds({ by: `${end} blocks` })),
        )
        .named(`the end of the sample at a raised pitch reads no marker: ${name}`),
    ),

    ...(
      [
        ['dc-16384-and-8192', 'gen-dc-16384-and-8192', 2, 0.20225, 0.101125],
        ['dc-full-scale', 'gen-dc-full-scale', 2, 0.40449, 0.40449],
        ['mono-dc-16384-centred', 'gen-mono-dc-16384-centred', 1, 0.20225, 0.20225],
      ] as const
    ).map(([name, file, channels, left, right]) => {
      const at = (value: number) => level(value, { tolerance: value / 1000 }).from('1 blocks').until('6 blocks');
      return voice(pcm(`ref/${file}.i16`, { frames: 200, channels }), { velocity: 127 })
        .for('7 blocks')
        .expect(at(left).on('left'), ...stereo(at(right).on('right')))
        .named(`level at full volume: ${name}`);
    }),

    voice(TONE, { velocity: 127 })
      .for('60 blocks')
      .expect(
        tone('750 Hz', { level: 0.19751, tolerance: 0.000395 }).from('2 blocks').until('58 blocks').on('left'),
        ...stereo(tone('750 Hz', { level: 0.19751, tolerance: 0.000395 }).from('2 blocks').until('58 blocks').on('right')),
      )
      .named('level at full volume: tone'),

    // A second note starts at the first frame of its own sample on both channels.
    ...(
      [
        ['stereo over stereo mid-note', PAIR, OTHER, 3],
        ['mono over stereo mid-note', PAIR, OTHER_MONO, 3],
        ['stereo over mono mid-note', { ...PAIR, channels: 1 }, OTHER, 3],
        ['stereo over mono after its end', { ...PAIR, channels: 1 }, OTHER, 9],
        ['mono over stereo after its end', PAIR, OTHER_MONO, 9],
      ] as const
    ).map(([name, first, second, blocks]) =>
      play(note('C4'))
        .load(0, first)
        .load(1, second)
        .set({ SMP: 0, START: 0, END: 127, PLAY: 3, PITCH: 64 })
        .for(`${blocks} blocks`)
        .next(note('C4'))
        .set({ SMP: 1 })
        .for('8 blocks')
        .expect(matches(`ref/pair-${name.replaceAll(' ', '-')}`).from(`${blocks} blocks`))
        .named(`a second note starts at frame 0 on both channels: ${name}`),
    ),
  ];
});
