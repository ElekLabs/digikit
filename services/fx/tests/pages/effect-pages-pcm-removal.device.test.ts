import { SINE } from '@digi/regression/runtime/fixtures.ts';
import { effectPagesSuite } from './effect-pages-suite.ts';

// The DSP's audio: the free-index check, then the stock audio after the effect is removed, bit for bit. One device suffices: the removal path is device-independent (Em 2026-12-13).
effectPagesSuite({ legs: [{ name: 'free indices PCM', dsp: 'sharc', machines: [SINE], removalPcm: true }], devices: ['dn2'] });
