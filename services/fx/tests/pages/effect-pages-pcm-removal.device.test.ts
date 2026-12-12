import { effectPagesSuite } from './effect-pages-suite.ts';

// The DSP's audio: the free-index check, then the stock audio after the effect is removed, bit for bit.
effectPagesSuite([{ name: 'free indices PCM', dsp: 'sharc', removalPcm: true }]);
