// The baseline of every machine and effect, with all limits.
import {
  check,
  chord,
  clean,
  click,
  clipping,
  conformance,
  correlation,
  dc,
  dropout,
  dspTest,
  jump,
  note,
  play,
  safe,
  sine,
  sineSample,
  smooth,
  stability,
  stereo,
  sweep,
  tail,
  wiggle,
  zipper,
  type Module,
  type Parameter,
} from './src/index.ts';

// Elektron has no value under movement of a sample position.
const samplePositions = ['START', 'END', 'LOOP'];

const safeChecks = safe(conformance().atMost(0));

const cleanChecks = clean(
  clipping().atMost(0),
  dc().below('-50 dBFS').orShareUnder('10 %'),
  stability().atMost('+6 dB'),
  correlation().atLeast(-0.5),
);

// Measured on effects only: the stock envelope closes a machine, and a machine has no input.
const effectChecks = clean(tail().atMost('5 s'), stereo().atMost('+3 dB'));

const cleanWhileMoving = clean(dropout().atLeast('-20 dB'));

const smoothWhileMoving = smooth(
  click()
    .below('-30 dB')
    .provisional()
    .noReference(...samplePositions),
  zipper()
    .below('-60 dB')
    .provisional()
    .noReference(...samplePositions),
);

const sounds = (module: Module, quick: boolean) => {
  const all =
    module.kind === 'effect'
      ? [sine('220 Hz', '-12 dBFS'), sine('1 kHz', '-12 dBFS'), chord()]
      : module.playsSamples
        ? [sineSample('219 Hz'), sineSample('999 Hz')]
        : [note('A2'), note('A4')];
  return quick ? all.slice(-1) : all;
};

const movements = (p: Parameter, quick: boolean) =>
  p.stepped
    ? [jump('min', 'max'), jump('max', 'min')]
    : [sweep('min', 'max', '2 s'), jump('max', 'min'), jump('min', 'max'), ...(quick ? [] : [wiggle('8 Hz', '1 s')])];

export default dspTest('Baseline', ({ module, quick }) => [
  check(module).expect(...safeChecks, ...cleanChecks, ...(module.kind === 'effect' ? effectChecks : [])),
  ...module.parameters.map((p) =>
    play(...sounds(module, quick))
      .move(p, ...movements(p, quick))
      .expect(...cleanWhileMoving, ...smoothWhileMoving),
  ),
]);
