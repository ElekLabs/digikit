// The note at the default values: what the voice puts out is compared with the stored pin.
import { dspTest, note, play, unchanged } from '@digi/dsp-test';

export default dspTest('Note', () => [
  play(note('C4'))
    .for('375 blocks')
    .expect(unchanged())
    .named('note 60 at the default parameters is pinned'),
]);
