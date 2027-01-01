// What the case files of tests/dsp do not hold for the peer voice, src/voice/peer/shot.c, compiled for the host and played by
// tests/voice-host.c: the pin of its output bits, and reads outside the sample (shot-peer-voice.integration.test.ts runs
// the cases).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { PyRandom, noise } from '@digi/sharc-rig-kit';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { buildVoiceHost } from './build-voice-host.ts';
import { LENGTHS, describeCase, sweepCases, type Knobs } from './sweep-cases.ts';

const module = path.join(import.meta.dirname, '..');

let directory = '';
let binary = '';

beforeAll(() => {
  directory = fs.mkdtempSync(path.join(os.tmpdir(), 'shot-voice-'));
  binary = buildVoiceHost(directory);
});

afterAll(() => fs.rmSync(directory, { recursive: true, force: true }));

// A guard against an accidental change of the sound, not a proof that the sound is right: the outputs of the voice as it was before it used the SDK's fixed-point verbs and
// reader (finding 254), for the scripts of peer-voice-old-scripts.txt. A change of sound that is meant replaces them.
it('plays the pinned scripts with the output bits of the old voice', () => {
  const pcm = path.join(directory, 'guard.bin');
  const frames = new Int16Array(600);
  let x = 1n;
  for (let i = 0; i < frames.length; i++) {
    x = (x * 1103515245n + 12345n) % 2n ** 31n;
    frames[i] = Number((x >> 8n) & 0xffffn);
  }
  frames.fill(-32768, 100, 110);
  fs.writeFileSync(pcm, new Uint8Array(frames.buffer));
  const scripts = fs.readFileSync(path.join(module, 'tests/peer-voice-old-scripts.txt'), 'utf8').replaceAll('PCM', pcm);
  const got = scripts
    .trim()
    .split('\n\n')
    .map((script) => execFileSync(binary, { timeout: 120_000, input: `${script.split('\n').filter((l) => !l.startsWith('#')).join('\n')}\n`, encoding: 'utf8' }))
    .join('');
  expect(got).toBe(fs.readFileSync(path.join(module, 'tests/peer-voice-old-outputs.txt'), 'utf8'));
});

// A change of direction turns the side of the sample that a fade reads from: PLAY 7 to 6 in the fade at the start of a loop that ends at the sample's end, and 6 to 7 in
// the fade at the end of a loop that starts near frame 0. The voice host's PCM buffer has the length of the sample, so a read outside it ends the run (the sanitizer).
it.each([
  { flip: 'forward to reverse, END at the last frame', from: 7, to: 6, end: 0x7f00, loop: 0x4000, blocks: 11 },
  { flip: 'reverse to forward, a loop from near frame 0', from: 6, to: 7, end: 0x4000, loop: 0x100, blocks: 2 },
])('stays inside the sample: $flip', ({ from, to, end, loop, blocks }) => {
  const pcm = path.join(directory, 'flip.bin');
  fs.writeFileSync(pcm, new Uint8Array(new Int16Array(600).fill(1000).buffer));
  const knobs = (mode: number) => `params 0 0 ${end} ${mode << 8} 16384 ${loop} ${0x7f00}`;
  const script = [`pcm 0 600 48000 7 ${pcm}`, knobs(from), 'note 60 100', 'trig', `render ${blocks}`, knobs(to), 'render 40'];
  const text = execFileSync(binary, { timeout: 120_000, input: `${script.join('\n')}\n`, encoding: 'utf8' });
  expect(text.trim().split('\n')).toHaveLength(blocks + 40);
});

// The cases of sweep.rig.test.ts on the peer voice, which is mono: one player for all of them, a note after a note. Its PCM
// buffers have the samples' lengths, so a read outside one ends the run (the sanitizer).
it('plays every setting inside the sample and within full scale', () => {
  const cases = sweepCases(new PyRandom(1));
  const words = (k: Knobs, smp: number) => `params ${smp << 8} ${k.start} ${k.end} ${k.play} ${k.pitch} ${k.loop} ${k.xfd}`;
  const script = LENGTHS.map((frames, at) => {
    const pcm = path.join(directory, `sweep-${frames}.bin`);
    fs.writeFileSync(pcm, new Uint8Array(new Int16Array(noise(1, frames)).buffer));
    return `pcm ${at} ${frames} 48000 7 ${pcm}`;
  });
  script.push('note 60 100');
  for (const c of cases) {
    const smp = LENGTHS.indexOf(c.frames as (typeof LENGTHS)[number]);
    script.push(words(c.knobs, smp), 'trig');
    let block = 0;
    for (const move of c.moves) {
      script.push(`render ${move.block - block}`, words(move.knobs, smp));
      block = move.block;
    }
    script.push(`render ${c.blocks - block}`);
  }
  const text = execFileSync(binary, { timeout: 120_000, maxBuffer: 1 << 26, input: `${script.join('\n')}\n`, encoding: 'utf8' });
  const lines = text.trim().split('\n');
  expect(lines).toHaveLength(cases.reduce((n, c) => n + c.blocks, 0));
  const view = new DataView(new ArrayBuffer(4));
  const value = (hex: string) => (view.setUint32(0, Number.parseInt(hex, 16)), view.getFloat32(0));
  let line = 0;
  const loud = cases.flatMap((c, at) => {
    const values = lines.slice(line, (line += c.blocks)).flatMap((l) => l.split(' ').slice(2).map(value));
    const bad = values.find((x) => !(Math.abs(x) <= 1));
    return bad === undefined ? [] : [`a value of ${bad}: ${describeCase(c, at)}`];
  });
  expect(loud).toEqual([]);
});
