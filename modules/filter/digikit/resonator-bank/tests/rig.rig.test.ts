import path from 'node:path';
import { filterSuite } from '@digi/sharc-rig-kit/suite';

const source = path.resolve(import.meta.dirname, '../src/dsp/resonator_bank.s');

// Instructions for one block; the same on both devices. `coef` runs once for a voice, `process` once for each channel.
filterSuite('digikit/resonator-bank', { prefix: 'rbnk', sources: [source] }, { coef: 585, process: 1195 });
