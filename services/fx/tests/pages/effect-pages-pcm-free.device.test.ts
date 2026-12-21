import { SINE } from '@digi/regression/runtime/fixtures.ts';
import { effectPagesSuite } from './effect-pages-suite.ts';

// The DSP's audio: stock FX audio is unchanged by writes to the free kit indices. The other device runs this check in `effect-pages-pcm-removal`.
effectPagesSuite({ legs: [{ name: 'free indices PCM', dsp: 'sharc', machines: [SINE] }], devices: ['dt2'] });
