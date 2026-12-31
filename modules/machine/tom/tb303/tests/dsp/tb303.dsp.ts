// The routine against its float32 model (tb303_ref.py; the tables in ref/) and its cost.
import { dspTest, instructions, matches, note, peak, play, release } from '@digi/dsp-test';

export default dspTest('TB303', () => {
  type Values = [number, number, number, number, number, number, number];
  const line = (at: string, velocity: number, values: Values) => {
    // the tables are of these exact words: a knob value is its word divided by 256
    const [TUNE, WAVE, CUTOFF, RESONANCE, ENVMOD, DECAY, ACCENT] = values.map((word) => word / 256);
    return play(note(at, { velocity })).set({
      TUNE: TUNE!,
      WAVE: WAVE!,
      CUTOFF: CUTOFF!,
      RESONANCE: RESONANCE!,
      'ENV-MOD': ENVMOD!,
      DECAY: DECAY!,
      ACCENT: ACCENT!,
    });
  };
  const first: Values = [16384, 0, 13005, 19507, 26010, 9754, 32512];
  const WAVE = 256 / 256;
  const second = () => line('F2', 90, first).for('20 blocks');

  return [
    ...(
      [
        ['saw', 'C2', 80, [16384, 0, 9754, 22758, 19507, 13005, 32512]],
        ['square-accent', 'C3', 120, [16384, 256, 16256, 29261, 32512, 0, 16256]],
        ['closed-no-env', 'A2', 64, [16384, 0, 0, 0, 0, 32512, 0]],
        ['open-tuned', 'C4', 101, [17920, 0, 32512, 16256, 9754, 26010, 9754]],
        ['high', 'C6', 127, [16384, 256, 26010, 32512, 26010, 6502, 32512]],
      ] as const
    ).map(([name, at, velocity, values]) =>
      line(at, velocity, [...values])
        .for('60 blocks')
        .expect(matches(`ref/model-${name}.f32`, { within: 1e-5 }), peak({ min: 0.05 }))
        .named(`the routine matches the model: ${name}`),
    ),

    // A note after a note: a held one slides, a released one jumps.
    ...[0, 5].flatMap((track) => [
      second()
        .onTrack(track)
        .next(note('F3', { velocity: 110 }))
        .set({ WAVE })
        .for('30 blocks')
        .expect(matches('ref/slide-held.f32', { within: 1e-5 }))
        .named(`a note after a note, held-slides, track ${track}`),
      second()
        .onTrack(track)
        .next(release())
        .for('3 blocks')
        .next(note('F3', { velocity: 110 }))
        .set({ WAVE })
        .for('30 blocks')
        .expect(matches('ref/slide-released.f32', { within: 1e-5 }))
        .named(`a note after a note, released-jumps, track ${track}`),
    ]),

    // the routine's declared budget (7500) plus the adapter and the guard
    line('C4', 120, [16384, 0, 16256, 16256, 16256, 16256, 32512])
      .for('4 blocks')
      .expect(instructions({ atMost: 8399, of: 'first' }), instructions({ atMost: 8399, of: 'steady' }))
      .named('the cost per block'),
  ];
});
