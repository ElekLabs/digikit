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
import { SINE, faultOf, jumpCases } from './jump-cases.ts';
import { BOUND, faultOf as longFaultOf, idealSteps, longLoopCases, pcm16, playOf } from './long-loop-cases.ts';
import { LENGTHS, describeCase, sweepCases, type Case, type Knobs } from './sweep-cases.ts';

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

const words = (k: Knobs, smp: number) => `params ${smp << 8} ${k.start} ${k.end} ${k.play} ${k.pitch} ${k.loop} ${k.xfd}`;

/** The script lines that play a case on the pool entry `smp`. */
function lines(c: Case, smp: number): string[] {
  const script = [words(c.knobs, smp), 'trig'];
  let block = 0;
  for (const move of c.moves) {
    script.push(`render ${move.block - block}`, words(move.knobs, smp));
    block = move.block;
  }
  script.push(`render ${c.blocks - block}`);
  return script;
}

/** The values of each case that the player printed, one list a case. */
function outputs(text: string, cases: readonly Case[]): number[][] {
  const printed = text.trim().split('\n');
  expect(printed).toHaveLength(cases.reduce((n, c) => n + c.blocks, 0));
  const view = new DataView(new ArrayBuffer(4));
  const value = (hex: string) => (view.setUint32(0, Number.parseInt(hex, 16)), view.getFloat32(0));
  let line = 0;
  return cases.map((c) => printed.slice(line, (line += c.blocks)).flatMap((l) => l.split(' ').slice(2).map(value)));
}

const run = (script: string[]): string =>
  execFileSync(binary, { timeout: 120_000, maxBuffer: 1 << 26, input: `${script.join('\n')}\n`, encoding: 'utf8' });

// The cases of sweep.rig.test.ts on the peer voice, which is mono: one player for all of them, a note after a note. Its PCM
// buffers have the samples' lengths, so a read outside one ends the run (the sanitizer).
it('plays every setting inside the sample and within full scale', () => {
  const cases = sweepCases(new PyRandom(1));
  const script = LENGTHS.map((frames, at) => {
    const pcm = path.join(directory, `sweep-${frames}.bin`);
    fs.writeFileSync(pcm, new Uint8Array(new Int16Array(noise(1, frames)).buffer));
    return `pcm ${at} ${frames} 48000 7 ${pcm}`;
  });
  script.push('note 60 100');
  for (const c of cases) script.push(...lines(c, LENGTHS.indexOf(c.frames as (typeof LENGTHS)[number])));
  const played = outputs(run(script), cases);
  const loud = cases.flatMap((c, at) => {
    const bad = played[at]!.find((x) => !(Math.abs(x) <= 1));
    return bad === undefined ? [] : [`a value of ${bad}: ${describeCase(c, at)}`];
  });
  expect(loud).toEqual([]);
});

it('does not jump when markers move again while a short fade runs', () => {
  const pcm = path.join(directory, 'sine.bin');
  fs.writeFileSync(pcm, new Uint8Array(new Int16Array(SINE).buffer));
  const jumps = jumpCases();
  const script = [`pcm 0 ${SINE.length} 48000 7 ${pcm}`, 'note 60 100', ...jumps.flatMap((j) => lines(j.case, 0))];
  const played = outputs(run(script), jumps.map((j) => j.case));
  const faults = jumps.flatMap((j, at) => {
    const fault = faultOf(played[at]!);
    return fault ? [`${j.name}: ${fault}`] : [];
  });
  expect(faults).toEqual([]);
});

it('plays long loops and long fades as the ideal signal', () => {
  const cases = longLoopCases();
  const lengths = [...new Set(cases.map((c) => c.frames))];
  const script = lengths.map((frames, at) => {
    const pcm = path.join(directory, `long-${frames}.bin`);
    const samples = new Int16Array(frames);
    for (let n = 0; n < frames; n++) samples[n] = pcm16(n);
    fs.writeFileSync(pcm, new Uint8Array(samples.buffer));
    return [at, frames, pcm] as const;
  });
  const failures: string[] = [];
  for (const c of cases) {
    const [slot, frames, pcm] = script[lengths.indexOf(c.frames)]!;
    const commands = [`pcm ${slot} ${frames} ${c.hz} 7 ${pcm}`, 'note 60 100'];
    c.steps.forEach((step, k) => {
      const { end, loop, xfd } = step.words;
      commands.push(words({ start: 0, end, loop, xfd, play: playOf(c), pitch: 16384 }, slot));
      // one block after note-on sets the voice up; then the cursor goes where the case looks
      if (k === 0) commands.push('trig', 'render 1');
      if (step.seek !== undefined) commands.push(`seek ${step.seek}`);
      commands.push(`render ${step.blocks}`);
    });
    const blocks = 1 + c.steps.reduce((n, step) => n + step.blocks, 0);
    const [all] = outputs(run(commands), [{ blocks } as Case]);
    let from = 32;
    const got = c.steps.map((step) => all!.slice(from, (from += 32 * step.blocks)));
    const fault = longFaultOf(c, idealSteps(c, true), got, () => BOUND);
    if (fault) failures.push(fault);
  }
  expect(failures).toEqual([]);
});
