// The two sidebands and the notches, by the tones of a fitted sine.
import { dspTest, peak, play, silence, sine, squareAndNoise, tone } from '@digi/dsp-test';

const heard = (hz: number, level: number, tolerance: number) => tone(`${hz} Hz`, { level, tolerance });
/** One beat of 0.25 Hz is 6000 blocks: the three tones stay apart in a fit over it. */
const first = (hz: number, level: number, tolerance: number) =>
  heard(hz, level, tolerance).from('300 blocks').until('6300 blocks').on('left');
const second = (hz: number, level: number, tolerance: number) =>
  heard(hz, level, tolerance).from('6600 blocks').until('12600 blocks').on('right');

export default dspTest('Notch', () => [
  play(sine('1500 Hz', 0.5))
    .set({ RATE: 0.25, DIR: 63, DENS: 0.5, DEPTH: 1 })
    .for('6300 blocks')
    .next()
    .set({ DIR: -64 })
    .for('6300 blocks')
    .expect(
      first(1500, 0.25, 0.002),
      first(1500.25, 0.25, 0.002),
      first(1499.75, 0, 0.003),
      second(1500, 0.25, 0.002),
      second(1499.75, 0.25, 0.002),
      second(1500.25, 0, 0.003),
      peak({ max: 1 }),
    )
    .named('the return holds the chosen sideband and half of the direct tone'),
  play(sine('1500 Hz', 0.5))
    .set({ RATE: 0.1, DIR: 0, DENS: 0, DEPTH: 1 })
    .for('160 blocks')
    .next()
    .set({ DENS: 1 })
    .for('160 blocks')
    .expect(
      heard(1500, 0.327, 0.005).from('80 blocks').until('160 blocks'),
      heard(1500, 0.149, 0.005).from('240 blocks').until('320 blocks'),
    )
    .named('DENS moves the standing notches'),
  play(squareAndNoise(1))
    .set({ RATE: 0.3, DIR: 63, DENS: 1, DEPTH: 0 })
    .for('100 blocks')
    .expect(silence())
    .named('DEPTH 0 is silent during a sweep'),
]);
