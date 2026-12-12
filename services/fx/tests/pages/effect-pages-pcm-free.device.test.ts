import { effectPagesSuite } from './effect-pages-suite.ts';

// The DSP's audio: stock FX audio is unchanged by writes to the free kit indices.
effectPagesSuite([{ name: 'free indices PCM', dsp: 'sharc' }]);
