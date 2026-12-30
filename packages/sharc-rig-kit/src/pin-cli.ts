/**
 * Show or write a PCM pin from a capture (docs/TESTING.md "PCM pins").
 *
 *   node packages/sharc-rig-kit/src/pin-cli.ts show  --wav CAPTURE.wav --pin PIN.json [--window FRAMES]
 *   node packages/sharc-rig-kit/src/pin-cli.ts write --wav CAPTURE.wav --pin PIN.json [--window FRAMES] [--exact] [--tol key=value,...] [--rig] [--plot PNG]
 *
 * `show` prints the measured numbers, beside the pin when it exists, and the differences; it exits 1 on a difference or a missing pin.
 * `write` prints the same report and then writes the pin: run it only after the report was approved. `--window` is the number of
 * frames from the onset (a new device pin; an existing pin keeps its own). `--exact` stores the SHA-256 of the analysed words: use it only
 * for a test that proves identical output. `--tol` sets tolerance fields (onset, level_db, band_db, pitch_cents, ...). `--rig` is for the pin of a module's own output on the rig, which also holds
 * the level of each block. `--plot` writes the sound and the pinned bands as a picture. `dsp-motion --tests --pin` calls this.
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { parseFloatWav } from '@digi/signal';
import { compare, measure, readPin, report, writePin, type Tolerance } from './pcmpin.ts';
import { wordsHash } from './analysis.ts';
import { plotPng, writePng } from './plot.ts';

const [cmd, ...rest] = process.argv.slice(2);
const arg = (name: string): string | undefined => {
  const i = rest.indexOf(`--${name}`);
  return i >= 0 ? rest[i + 1] : undefined;
};
const wav = arg('wav');
const pinFile = arg('pin');
if ((cmd !== 'show' && cmd !== 'write') || !wav || !pinFile) {
  console.error(
    'usage: pin-cli.ts show|write --wav CAPTURE.wav --pin PIN.json [--window FRAMES] [--exact] [--tol key=value,...]',
  );
  process.exit(2);
}
const { rate, channels, samples } = parseFloatWav(readFileSync(wav));
const pin = readPin(pinFile);
const windowArg = arg('window');
const windowFrames = pin ? (pin.version === 2 ? pin.window_frames : null) : windowArg ? Number(windowArg) : null;
const rig = rest.includes('--rig');
const m = measure(samples, { rate, channels, windowFrames, blockRms: rig || pin?.version === 1 });
console.log(pin ? 'expected (the pin) vs measured:' : 'measured (no pin yet):');
console.log(report(m.fp, pin));
const diffs = pin ? compare(pin, m.fp, { sha256: wordsHash(m.window) }) : [];
if (pin)
  console.log(diffs.length ? `differences:\n${diffs.map((d) => `  - ${d}`).join('\n')}` : 'within the tolerances');
const plot = arg('plot');
if (plot) writePng(plot, plotPng(path.basename(pinFile), diffs[0] ?? 'as pinned', m.mono, null, pin?.bandDb ?? null));
if (cmd === 'show') process.exit(pin && diffs.length === 0 ? 0 : 1);
const tolerance: Partial<Tolerance> = {};
for (const kv of (arg('tol') ?? '').split(',').filter(Boolean)) {
  const [k, v] = kv.split('=');
  (tolerance as Record<string, number>)[k!] = Number(v);
}
writePin(pinFile, m.fp, {
  tolerance: Object.keys(tolerance).length ? tolerance : undefined,
  exactSha256: rest.includes('--exact') ? wordsHash(m.window) : undefined,
});
console.log(`wrote ${pinFile}`);
