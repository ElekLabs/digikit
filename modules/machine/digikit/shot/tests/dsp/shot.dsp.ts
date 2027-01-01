// The voice of SHOT against the Python reader model of the module (shot_model.py; the tables in ref/): the window, pitch,
// pool entry, live edits, loops, the playhead, crossed markers and an LFO on a marker.
import {
  dspTest,
  instructions,
  matches,
  note,
  play,
  playhead,
  readFrame,
  replaced,
  silence,
  voiceEnds,
  peak,
  tone,
  pcm,
} from '@digi/dsp-test';
import { OTHER, PAIR, TONE, shot } from './voice.ts';

const words = (...list: number[]) => list.map((word) => word / 256);

export default dspTest('Shot', ({ module }) => {
  const { semitones, play: voice, stereo } = shot(module);
  const whole = (tag: string) => matches(`ref/${tag}`);
  const RAMP = pcm('ref/gen-ramp-1600.i16', { frames: 1600 });
  const PLANE = pcm('ref/sine-plane.i16', { frames: 1600 });
  const claimed = module.voiceCost;
  /** The ceiling of the note-on block of the dear case, per device. */
  const firstBlock: Record<string, number> = { dt2: 7065, dn2: 7391 };
  const NOT_PLAYABLE = ['not ready', 'closed', 'bad format', 'empty'] as const;
  /** An END or START word of each block, as the table generator computes it. */
  const lfo = (from: number, to: number, cycle: number, blocks: number) =>
    Array.from(
      { length: blocks },
      (_, k) =>
        Math.trunc(((from + to) / 2) * 256 - ((to - from) / 2) * 256 * Math.cos((2 * Math.PI * k) / cycle)) / 256,
    );

  return [
    voice().for('8 blocks').expect(whole('default-left-and-right')).named('default parameters play the whole sample'),

    // 4 and 5 are retired values of PLAY: LOOP and XFD are not heard.
    ...[4, 5].map((mode) =>
      voice(PAIR, { knobs: { PLAY: mode, LOOP: 64, XFD: 127 } })
        .for('8 blocks')
        .expect(whole('default-left-and-right'))
        .named(`PLAY ${mode} plays as FWD, whatever LOOP and XFD hold`),
    ),

    ...(
      [
        ['window', { START: 40, END: 100 }],
        ['end-only', { END: 50 }],
        ['reverse', { PLAY: 0, END: 90 }],
        ['reverse-start', { PLAY: 0, START: 20 }],
      ] as const
    ).map(([name, knobs]) =>
      voice(PAIR, { knobs })
        .for('8 blocks')
        .expect(whole(`start-end-and-play-select-the-frames-${name}`))
        .named(`start end and play select the frames: ${name}`),
    ),

    ...(
      [
        ['note+12', 'C5', 0, 'notep12'],
        ['note-12', 'C3', 0, 'note-12'],
        ['pitch+12', 'C4', 12, 'pitchp12'],
        ['pitch-12', 'C4', -12, 'pitch-12'],
        ['note+7,pitch+2.25', 'G4', 2.25, 'notep7-pitchp2-25'],
      ] as const
    ).map(([name, at, step, table]) =>
      voice(PAIR, { at, knobs: { PITCH: semitones(step) } })
        .for('8 blocks')
        .expect(whole(`pitch-is-the-note-plus-the-pitch-parameter-${table}`))
        .named(`pitch is the note plus the pitch parameter: ${name}`),
    ),

    voice({ ...PAIR, rate: 24000 })
      .for('12 blocks')
      .expect(whole('a-source-rate-of-24-khz-scales-the-cursor'))
      .named('a source rate of 24 kHz scales the cursor'),
    voice({ ...PAIR, channels: 1 })
      .for('8 blocks')
      .expect(whole('a-mono-sample-plays-centred'))
      .named('a mono sample plays centred'),
    voice(PAIR, { slot: 3 })
      .for('8 blocks')
      .expect(whole('another-pool-entry-reads-its-own-record'))
      .named('another pool entry reads its own record'),

    play(note('C4'))
      .load(2, PAIR)
      .load(5, OTHER)
      .set({ SMP: 2, START: 0, END: 127, PLAY: 3, PITCH: 64 })
      .for('8 blocks')
      .next(note('C4'))
      .set({ SMP: 5 })
      .for('8 blocks')
      .expect(
        matches('ref/two-records-left-and-right-first.f32').until('8 blocks'),
        matches('ref/two-records-left-and-right-second.f32').from('8 blocks'),
      )
      .named('two SMP values pick two records'),

    ...(
      [
        ['SMP 7', 7],
        ['SMP 15', 15],
        ['SMP 16', 16],
        ['modulated 0x13c9', 0x13c9 / 256],
        ['modulated 0x7f00', 127],
      ] as const
    ).map(([name, slot]) =>
      voice(PAIR, { knobs: { SMP: slot } })
        .for('8 blocks')
        .expect(whole('default-left-and-right'))
        .named(`an unpublished or out-of-range SMP plays the nearest published entry: ${name}`),
    ),

    [6, 1, 127, 0x13c9 / 256]
      .reduce(
        (run, slot) => run.next(note('C4')).force({ SMP: slot }).for('8 blocks'),
        play(note('C4'))
          .load(2, PAIR)
          .load(5, OTHER)
          .set({ SMP: 4, START: 0, END: 127, PLAY: 3, PITCH: 64 })
          .for('8 blocks'),
      )
      .expect(
        matches('ref/two-records-left-and-right-first.f32').until('8 blocks'),
        matches('ref/two-records-left-and-right-second.f32').from('8 blocks').until('16 blocks'),
        matches('ref/two-records-left-and-right-first.f32').from('16 blocks').until('24 blocks'),
        matches('ref/two-records-left-and-right-second.f32').from('24 blocks').until('32 blocks'),
        matches('ref/two-records-left-and-right-second.f32').from('32 blocks'),
      )
      .named('an unpublished SMP plays the nearest published entry below it, else above'),

    voice()
      .for('12 blocks')
      .expect(voiceEnds({ by: '10 blocks' }), silence().from('11 blocks'))
      .named('the voice ends after the sample'),

    voice()
      .for('2 blocks')
      .next(replaced(0))
      .for('1 blocks')
      .expect(
        peak({ min: 0.0001 }).until('2 blocks').on('left'),
        silence().from('2 blocks').on('both'),
        voiceEnds({ after: '1 blocks', by: '2 blocks' }),
      )
      .named('a stale token is silent and ends the voice'),

    ...NOT_PLAYABLE.map((state) =>
      voice(PAIR, { state })
        .for('2 blocks')
        .expect(silence().on('both'))
        .named(`an entry that is not playable is silent with no PCM read: ${state.replace('bad format', 'bad-fmt').replace(' ', '-')}`),
    ),

    // A dear block of the reader: a loop of 30 frames that most reads cross, four octaves up. The first block, the
    // note-on, has a ceiling of its own; the others keep to the voice cost that module.toml claims.
    ...(claimed === undefined
      ? []
      : [
          voice(PAIR, { at: 'C8', knobs: { START: 27636 / 256, PLAY: 2 } })
            .for('4 blocks')
            .expect(
              instructions({ atMost: firstBlock[module.device]!, of: 'first' }),
              instructions({ atMost: claimed, of: 'steady' }),
            )
            .named('instruction count is inside the ceiling'),
        ]),

    voice()
      .for('3 blocks')
      .next()
      .set({ PLAY: 0 })
      .for('8 blocks')
      .expect(whole('a-live-play-flip-to-reverse-turns-at-the-current-cursor'), readFrame(96).at('2 blocks'))
      .named('a live play flip to reverse turns at the current cursor'),
    voice()
      .for('3 blocks')
      .next()
      .set({ PLAY: 0 })
      .for('1 blocks')
      .expect(readFrame(64).at('3 blocks'))
      .named('a live play flip to reverse goes back from the cursor without a reset'),

    ...(
      [
        ['fwd-loop', 2],
        ['rev-loop', 1],
      ] as const
    ).map(([name, mode]) =>
      voice(PAIR, { knobs: { START: 6503 / 256, END: 63.5, PLAY: mode } })
        .for('6 blocks')
        .expect(whole(`loop-${name}`))
        .named(`a loop mode repeats the region seamlessly: ${name}`),
    ),

    voice(PAIR, { knobs: { START: 6503 / 256, END: 63.5, PLAY: 2 } })
      .for('3 blocks')
      .next()
      .set({ PLAY: 3 })
      .for('3 blocks')
      .expect(whole('loop-to-fwd'), voiceEnds({ by: '5 blocks' }))
      .named('a live switch from a loop to fwd ends at end with the ramp'),

    voice()
      .for('3 blocks')
      .next()
      .set({ END: 31.75 })
      .for('6 blocks')
      .expect(
        whole('a-live-end-moved-behind-the-cursor-ends-the-voice-with-the-short-fade'),
        voiceEnds({ after: '5 blocks', by: '8 blocks' }),
      )
      .named('a live end moved behind the cursor ends the voice with the short fade'),

    voice(PAIR, { knobs: { END: 63.5 } })
      .for('2 blocks')
      .next()
      .set({ END: 127 })
      .for('6 blocks')
      .expect(whole('a-live-end-moved-above-the-cursor-continues-to-the-new-end'))
      .named('a live end moved above the cursor continues to the new end'),

    voice()
      .for('3 blocks')
      .next()
      .set({ START: 95.25 })
      .for('5 blocks')
      .expect(whole('a-live-start-above-the-cursor-does-not-change-forward-play'))
      .named('a live start above the cursor does not change forward play'),

    voice(PAIR, { knobs: { PLAY: 0 } })
      .for('2 blocks')
      .next()
      .set({ START: 95.25 })
      .for('3 blocks')
      .expect(
        whole('a-live-start-above-the-cursor-counts-from-the-next-note-in-reverse'),
        readFrame(103).at('2 blocks'),
      )
      .named('a live start above the cursor counts from the next note in reverse'),

    voice(PAIR, { knobs: { PLAY: 0, START: 3252 / 256 } })
      .for('2 blocks')
      .next()
      .set({ START: 19508 / 256, END: 63.5 })
      .for('5 blocks')
      .expect(
        whole('a-live-end-at-or-below-start-in-reverse-ends-the-voice-with-the-ramp'),
        voiceEnds({ by: '7 blocks' }),
      )
      .named('a live end at or below start in reverse ends the voice with the ramp'),

    voice()
      .for('3 blocks')
      .next()
      .set({ START: 9754 / 256, END: 3252 / 256 })
      .for('5 blocks')
      .expect(
        whole('a-live-crossing-behind-the-cursor-ends-the-voice-with-the-ramp'),
        voiceEnds({ by: '7 blocks' }),
      )
      .named('a live crossing behind the cursor ends the voice with the ramp'),

    voice()
      .for('1 blocks')
      .next()
      .set({ START: 95.25, END: 63.5 })
      .for('6 blocks')
      .expect(
        whole('a-live-crossing-ahead-of-the-cursor-plays-on-to-the-new-end'),
        voiceEnds({ by: '6 blocks' }),
      )
      .named('a live crossing ahead of the cursor plays on to the new end'),

    words(16419, 16256, 16094, 9754, 16256, 22759)
      .reduce(
        (run, END) => run.next().set({ END }).for('2 blocks'),
        voice(PAIR, { knobs: { START: 63.5, END: 22759 / 256, PLAY: 2 } })
          .for('3 blocks'),
      )
      .expect(whole('crossed-live-sweep'))
      .named('a live end swept past start and back in a loop keeps looping'),

    // Moved markers of a loop count from the next pass: the pass that plays ends at the old end.
    voice(PAIR, { knobs: { START: 6503 / 256, END: 63.5, PLAY: 2 } })
      .for('3 blocks')
      .next()
      .set({ END: 9754 / 256 })
      .for('2 blocks')
      .expect(readFrame(48).at('3 blocks'), readFrame(40).at('4 blocks'))
      .named('a live end moved behind the cursor in a loop counts from the next pass'),
    // Of several moves within one pass the last one counts.
    voice(PAIR, { knobs: { START: 6503 / 256, END: 63.5, PLAY: 2 } })
      .for('3 blocks')
      .next()
      .set({ END: 127 })
      .for('1 blocks')
      .next()
      .set({ END: 9754 / 256 })
      .for('2 blocks')
      .expect(readFrame(48).at('3 blocks'), readFrame(40).at('4 blocks'))
      .named('the last of several moves within one pass counts'),
    // While a short fade runs a loop keeps its markers, and the reading that fades out keeps its rate.
    voice(PAIR, { knobs: { START: 1301 / 256, END: 17557 / 256, PLAY: 2 } })
      .for('3 blocks')
      .next()
      .set({ START: 17882 / 256, END: 32512 / 256 })
      .for('1 blocks')
      .next()
      .set({ PITCH: semitones(12) })
      .for('1 blocks')
      .next()
      .set({ START: 1301 / 256, END: 17557 / 256 })
      .for('4 blocks')
      .expect(whole('a-loop-moved-again-while-a-fade-runs'))
      .named('a loop moved again while a fade runs is taken after it'),
    voice(TONE, { knobs: {} })
      .for('10 blocks')
      .next()
      .set({ PLAY: 0 })
      .for('1 blocks')
      .next()
      .set({ PLAY: 3 })
      .for('4 blocks')
      .expect(readFrame(192).at('13 blocks'), readFrame(224).at('14 blocks'))
      .named('a second turn during the short fade waits for its end'),
    voice(TONE, { knobs: {} })
      .for('3 blocks')
      .next()
      .set({ START: 63.5 })
      .for('2 blocks')
      .next(note('C4'))
      .for('2 blocks')
      .expect(readFrame(160).at('4 blocks'), readFrame(3232).at('5 blocks'))
      .named('a moved start of a one-shot counts from the next note'),

    // A retrigger in mid-sample reads from the first frame again.
    voice()
      .for('3 blocks')
      .next(note('C4'))
      .for('2 blocks')
      .expect(readFrame(96).at('2 blocks'), readFrame(32).at('3 blocks'))
      .named('a retrigger in mid-sample restarts the cursor at the first frame'),

    ...(
      [
        ['forward', {}, '1 blocks', '6 blocks', true],
        ['reverse', { PLAY: 0, END: 90 }, '1 blocks', '4 blocks', true],
        ['loop', { PLAY: 2 }, '1 blocks', '14 blocks', false],
      ] as const
    ).map(([name, knobs, from, until, ends]) =>
      voice(PAIR, { knobs })
        .playheadOn(0)
        .for(ends ? '10 blocks' : '14 blocks')
        .expect(
          playhead().followsReading().from(from).until(until),
          ...(ends ? [playhead().off().at('9 blocks')] : []),
        )
        .named(`the playhead is the cursor: ${name}`),
    ),
    voice()
      .playheadOn(3)
      .for('5 blocks')
      .expect(playhead().off())
      .named('the playhead publishes nothing for a track that is not selected'),
    voice(PAIR, { slot: 5 })
      .playheadOn(0)
      .for('10 blocks')
      .expect(playhead().slot(5).from('1 blocks').until('6 blocks'), playhead().off().at('9 blocks'))
      .named('the playhead names the slot of a p-locked entry'),
    voice(PAIR, { slot: 2, knobs: { SMP: 7 } })
      .playheadOn(0)
      .for('10 blocks')
      .expect(playhead().slot(2).from('1 blocks').until('6 blocks'), playhead().off().at('9 blocks'))
      .named('the playhead names the entry that sounds when the chosen one is empty'),

    // An END at or before START plays the piece between the two.
    ...(
      [
        ['end before start', 16256, 6503, 3],
        ['reverse', 16256, 6503, 0],
        ['fwd loop', 16256, 6503, 2],
        ['rev loop', 16256, 6503, 1],
        ['end one frame after start loops', 16256, 16419, 2],
        ['end equal to start', 16256, 16256, 3],
        ['end one frame before start', 16419, 16256, 3],
        ['start and end at the very end', 32512, 32512, 3],
        ['start and end at the very start loops', 0, 0, 2],
        ['start at the very end and end at the very start', 32512, 0, 3],
        ['the whole sample in reverse', 32512, 0, 0],
      ] as const
    ).map(([name, start, end, mode]) =>
      voice(PAIR, { knobs: { START: start / 256, END: end / 256, PLAY: mode } })
        .for('8 blocks')
        .expect(whole(`crossed-${name.replaceAll(' ', '-')}`))
        .named(`an end at or before start plays the piece between: ${name}`),
    ),

    // The shortest piece of a longer sample: both channels are the one table.
    ...(
      [
        ['at the closest knob positions', 16338, 16354],
        ['equal', 16338, 16338],
        ['crossed by less', 16346, 16338],
      ] as const
    ).map(([name, start, end]) =>
      voice(TONE, { knobs: { START: start / 256, END: end / 256 } })
        .for('2 blocks')
        .expect(
          matches('ref/crossed-length-6400.f32').on('left'),
          ...stereo(matches('ref/crossed-length-6400.f32').on('right')),
        )
        .named(`the shortest piece of a longer sample: ${name}`),
    ),
    voice({ ...TONE, frames: 5080 }, { knobs: { START: 16487 / 256, END: 16487 / 256 } })
      .for('2 blocks')
      .expect(matches('ref/crossed-tie-5080.f32'))
      .named('the shortest piece at a rounding tie is even'),

    // An LFO on one edge of a loop: a new word each block.
    ...(
      [
        ['forward loop, END across START', 'fwd-end-8-120', 2, 'END', 8, 120, 64, [75, 24, 8]],
        ['forward loop, START rising and falling', 'fwd-start-8-100', 2, 'START', 8, 100, 127, [75, 24]],
        ['reverse loop, END rising and falling', 'rev-end-16-120', 1, 'END', 16, 120, 8, [75, 24]],
        ['reverse loop, END across START', 'rev-end-8-120', 1, 'END', 8, 120, 64, [75, 24, 8]],
      ] as const
    ).flatMap(([name, table, mode, edge, low, high, other, cycles]) =>
      cycles.map((cycle) =>
        voice(RAMP, { at: 'C2', knobs: { [edge]: undefined, [edge === 'END' ? 'START' : 'END']: other, PLAY: mode } })
          .eachBlock(edge, lfo(low, high, cycle, Math.min(Math.max(2 * cycle, 96), 300)))
          .expect(matches(`ref/lfo-${table}-${cycle}.f32`))
          .named(`an LFO, ${name}: ${cycle} blocks a cycle`),
      ),
    ),

    // A moving edge at a pitch between frames: every sample as the model with exact neighbours.
    ...(
      [
        ['7 semitones up', 'G4', 0, 67, 16384],
        ['7 semitones down', 'F3', 0, 53, 16384],
        ['three quarters of a semitone up', 'C4', 0.75, 60, 16896],
      ] as const
    ).flatMap(([pitch, at, step, number, word]) =>
      (
        [
          ['forward loop, START moving', 2, 'START', 8, 100, 127, 'start'],
          ['reverse loop, END moving', 1, 'END', 16, 120, 8, 'end'],
        ] as const
      ).map(([name, mode, edge, low, high, other, table]) =>
        voice(PLANE, {
          at,
          knobs: {
            PITCH: semitones(step),
            [edge]: undefined,
            [edge === 'END' ? 'START' : 'END']: other,
            PLAY: mode,
          },
        })
          .eachBlock(edge, lfo(low, high, 75, 150))
          .expect(matches(`ref/pitched-${table}-${number}-${word}.f32`))
          .named(`exact neighbours with a moving edge: ${name}, ${pitch}`),
      ),
    ),

    // A pure tone keeps its level at any pitch.
    ...(
      [
        ['unison', 'C4', '300 Hz'],
        ['octave-up', 'C5', '600 Hz'],
        ['octave-down', 'C3', '150 Hz'],
      ] as const
    ).map(([name, at, at_]) =>
      voice(PLANE, { at })
        .for('20 blocks')
        .expect(tone(at_, { level: 0.19751, tolerance: 0.00395 }).from('2 blocks').until('18 blocks'))
        .named(`a pure tone keeps its level at any pitch: ${name}`),
    ),
  ];
});
