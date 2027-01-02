#!/usr/bin/env node
// Did something move a note? Compares the note starts and levels of one recording with two reference recordings of the same pattern.
// Use: docs/design/dn2-sample-pool.md section 9.6. Exit 0: passed. 1: failed. 2: the recordings cannot decide.
import fs from 'node:fs';
import { parseArgs } from 'node:util';

import { dbfs, parseWave, rms } from '../../packages/signal/src/index.ts';

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    notes: { type: 'string', default: '64' },
    'threshold-db': { type: 'string', default: '-40' },
    'gap-ms': { type: 'string', default: '50' },
  },
});
if (positionals.length !== 3) {
  console.error('use: note_compare.mjs QUIET1.wav QUIET2.wav TEST.wav [--notes 64] [--threshold-db -40] [--gap-ms 50]');
  process.exit(2);
}
const COUNT = Number(values.notes);
const THRESHOLD = 10 ** (Number(values['threshold-db']) / 20);
const BLOCK = 32; // one DSP block: a recording with more jitter than this cannot show a late note
const LEVEL_MARGIN_DB = 0.1;
const LEVEL_FRAMES = 4800;

/** The note starts (a sample above the threshold after `gap-ms` of quiet) and the level of the first 100 ms of each note. */
function notes(file) {
  const { rate, channels, samples } = parseWave(fs.readFileSync(file));
  const gap = Math.round((Number(values['gap-ms']) * rate) / 1000);
  const mono = Float64Array.from({ length: samples.length / channels }, (_, i) => {
    let v = 0;
    for (let c = 0; c < channels; c++) {
      const s = samples[i * channels + c];
      if (Math.abs(s) > Math.abs(v)) v = s;
    }
    return v;
  });
  const found = [];
  let quiet = gap;
  for (let i = 0; i < mono.length && found.length < COUNT; i++) {
    if (Math.abs(mono[i]) <= THRESHOLD) quiet++;
    else {
      if (quiet >= gap) found.push(i);
      quiet = 0;
    }
  }
  if (found.length < COUNT) {
    console.error(`${file}: ${found.length} notes found, ${COUNT} needed`);
    process.exit(2);
  }
  return {
    starts: found.map((at) => at - found[0]),
    levels: found.map((at) => {
      const window = mono.subarray(at, at + LEVEL_FRAMES);
      return dbfs(rms(window));
    }),
  };
}

const [a, b, test] = positionals.map(notes);
const worst = (diffs) =>
  diffs.reduce((w, v, i) => (v > w.value ? { value: v, note: i + 1 } : w), { value: 0, note: 0 });
const jitter = worst(a.starts.map((s, i) => Math.abs(s - b.starts[i])));
const moved = worst(test.starts.map((s, i) => Math.min(Math.abs(s - a.starts[i]), Math.abs(s - b.starts[i]))));
const spread = worst(a.levels.map((l, i) => Math.abs(l - b.levels[i])));
const level = worst(test.levels.map((l, i) => Math.min(Math.abs(l - a.levels[i]), Math.abs(l - b.levels[i]))));
const levelLimit = spread.value + LEVEL_MARGIN_DB;

console.log(`${COUNT} notes`);
console.log(
  `start: jitter between the two references ${jitter.value} samples; test recording ${moved.value} (note ${moved.note})`,
);
console.log(
  `level: spread between the two references ${spread.value.toFixed(3)} dB; test recording ${level.value.toFixed(3)} dB (note ${level.note})`,
);
if (jitter.value >= BLOCK) {
  console.log(`NO RESULT: the jitter is ${BLOCK} samples or more, so a move of one DSP block would not show`);
  process.exit(2);
}
const failed = moved.value > jitter.value || !(level.value <= levelLimit);
console.log(failed ? 'FAIL' : 'PASS');
process.exit(failed ? 1 : 0);
