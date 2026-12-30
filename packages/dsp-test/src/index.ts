// The builders of a DSP test file (`*.dsp.ts`). Pure: no file, network or device access.
export {
  Bound,
  clean,
  click,
  clipping,
  conformance,
  correlation,
  dc,
  dropout,
  safe,
  smooth,
  stability,
  stereo,
  tail,
  zipper,
} from './check.ts';
export { inputTimes, instructions, matches, peak, sameChannels, silence, tone } from './output-check.ts';
export { jump, sweep, wiggle, type Movement, type Position } from './movement.ts';
export { type Declaration, type Module, type Parameter } from './module.ts';
export * from './plan.ts';
export { moduleFolderOf, planFor, plansFor } from './plan-for.ts';
export { chord, note, recording, sine, sineSample, squareAndNoise, unrepeating } from './sound.ts';
export { check, dspTest, play, type DspTest, type Listed, type TestContext } from './test.ts';
