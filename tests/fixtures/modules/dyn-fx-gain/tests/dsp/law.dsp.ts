// The gain law of the fixture and the MIX of the runtime, which every effect has: dry + mix * (wet - dry). The runtime
// ramps a change of the mix over the first block.
import { dspTest, inputTimes, play, unrepeating } from '@digi/dsp-test';

export default dspTest('Law', () => [
  ...[0.5, 1, 1.27].map((gain) =>
    play(unrepeating())
      .set({ GAIN: gain })
      .for('8 blocks')
      .expect(inputTimes(gain))
      .named(`GAIN ${gain} multiplies the input by ${gain}`),
  ),
  play(unrepeating())
    .set({ GAIN: 0.5 })
    .mix(0)
    .for('8 blocks')
    .expect(inputTimes(1, { within: 0 }))
    .named('MIX 0 is the dry input bit for bit'),
  ...(
    [
      [0.5, 1.135],
      [1, 1.27],
    ] as const
  ).map(([mix, gain]) =>
    play(unrepeating())
      .set({ GAIN: 1.27 })
      .mix(mix)
      .for('8 blocks')
      .expect(inputTimes(gain).from('1 blocks'))
      .named(`MIX ${mix} of GAIN 1.27 multiplies the input by ${gain}`),
  ),
  play(unrepeating())
    .set({ GAIN: 0.5 })
    .mix(1)
    .for('4 blocks')
    .next()
    .mix(0)
    .for('8 blocks')
    .expect(inputTimes(1, { within: 0 }).from('5 blocks'))
    .named('MIX turned to 0 gives the dry input again'),
]);
