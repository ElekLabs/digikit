// The cases of tests/rig/shot.toml and shot-playback.toml (the one case table of both voices) on the peer voice, src/voice/peer/shot.c, compiled for the host and played by
// tests/voice-host.c. The SHARC voice runs the same table on the rig (rig.rig.test.ts). The peer voice is mono: the case planes serve as its mono entry (the left plane;
// the peer store folds stereo to (L + R) / 2 itself) and the output is compared with the left reference tables; where the SHARC voice's finer reader makes a table differ, the linear reader's table of
// the same name in ref/peer/ is the peer's. Not run here: the cursor and instruction checks (SHARC state words and instruction counts),
// the right channel, and a case that pokes the SHARC control words of the pool (`ctl`).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { C_SANITIZE_FLAGS } from '@digi/test-support/c-harness';
import { evaluate, loadRigFile, readF32, type Check, type RigCase, type Trace } from '@digi/sharc-rig-kit';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

const module = path.join(import.meta.dirname, '..');
const rigDir = path.join(module, 'tests/rig');
/** The peer voice has no FPU: it computes in fixed point and the float32 reference of the SHARC voice differs in the last bits (and the rate in the last unit of Q16.16); the largest difference is about 1.3e-7. */
const ATOL = 5e-7;
const SHARC_ONLY_CHECKS = new Set(['cursor', 'instructions', 'playhead']);

let directory = '';
let binary = '';

beforeAll(() => {
  directory = fs.mkdtempSync(path.join(os.tmpdir(), 'shot-voice-'));
  binary = path.join(directory, 'voice-host');
  execFileSync(
    'cc',
    [
      '-std=c11',
      '-fno-strict-aliasing',
      '-Wall',
      '-Wextra',
      '-Werror',
      ...C_SANITIZE_FLAGS,
      '-I',
      path.join(module, '../../../../sdk/include'),
      '-I',
      path.join(module, 'src'),
      path.join(module, 'tests/voice-host.c'),
      path.join(module, 'src/voice/peer/shot.c'),
      '-o',
      binary,
    ],
  );
});

afterAll(() => fs.rmSync(directory, { recursive: true, force: true }));

const isRight = (c: Check) => c.channel === 'right';
/** The linear reader's table of the same name, where the SHARC voice's finer reader makes the two differ. */
const peerTable = (k: Check): Check => {
  if (typeof k.file !== 'string') return k;
  const linear = `ref/peer/${path.basename(k.file)}`;
  return fs.existsSync(path.join(rigDir, linear)) ? { ...k, file: linear } : k;
};
const checksOf = (c: RigCase): Check[] => (c.check ?? []).filter((k) => !SHARC_ONLY_CHECKS.has(k.kind) && !isRight(k)).map(peerTable);
const pokesControl = (c: RigCase) => (c.step ?? []).some((s) => (s.pokes ?? []).some(([target]) => target === 'ctl'));

/** Plays a case on the peer voice; the trace is in the blocks of the case (a trigger block of the DN2 case is silent: the note-on runs in the next block). */
function play(c: RigCase): Trace {
  const lead = (c.device ?? []).includes('dn2') && !(c.device ?? []).includes('dt2');
  const lines: string[] = [];
  for (const p of c.pool ?? []) {
    // the left plane: the first `frames` words of the file
    lines.push(`pcm ${p.index} ${p.frames} ${p.rate} ${p.token ?? 7} ${path.join(rigDir, p.planes)}`);
  }
  const params: Record<string, number> = {};
  const order = ['smp', 'start', 'end', 'play', 'pitch', 'loop', 'xfd'];
  const shape: { lead: boolean; blocks: number }[] = [];
  let first = true;
  for (const step of c.step ?? [{}]) {
    for (const [, word, value] of step.pokes ?? []) lines.push(`poke ${word} ${value}`);
    Object.assign(params, step.params ?? {});
    // a tune word of the DT2 (a semitone for each 256) in the peer voice's own unit of PITCH (3/2048 of a semitone): the same offset
    if (c.pitch_on_tune && step.params?.pitch !== undefined) params.pitch = 0x4000 + ((step.params.pitch - 0x4000) * 8) / 3;
    lines.push(`params ${order.map((k) => params[k] ?? 0).join(' ')}`);
    if (step.note !== undefined || step.vel !== undefined || first) lines.push(`note ${step.note ?? 60} ${step.vel ?? 100}`);
    first = false;
    const trigger = step.trigger ?? !step.release;
    const blocks = step.blocks ?? 1;
    if (trigger) lines.push('trig');
    const silent = trigger && lead ? 1 : 0;
    lines.push(`render ${blocks - silent}`);
    shape.push({ lead: silent === 1, blocks });
  }
  const text = execFileSync(binary, { timeout: 120_000, input: `${lines.join('\n')}\n`, encoding: 'utf8' });
  const rendered = text
    .trim()
    .split('\n')
    .map((l) => {
      const [, status, ...words] = l.split(' ');
      const bytes = new Uint8Array(new Uint32Array(words.map((w) => parseInt(w, 16))).buffer);
      return { status: Number(status), samples: Array.from(new Float32Array(bytes.buffer)) };
    });
  const trace: Trace = { out: [], right: [], cursor: [], instructions: [], active: [], failure: null };
  let k = 0;
  shape.forEach((s) => {
    for (let b = 0; b < s.blocks; b++) {
      if (b === 0 && s.lead) {
        trace.out.push(Array.from({ length: 32 }, () => 0));
        trace.active.push(1);
      } else {
        const r = rendered[k++]!;
        trace.out.push(r.samples);
        trace.active.push(r.status & 1 ? 0 : 1);
      }
    }
  });
  expect(k).toBe(rendered.length);
  return trace;
}

describe('the peer voice runs the case table of the SHARC voice', () => {
  const cases = ['shot.toml', 'shot-playback.toml']
    .flatMap((f) => loadRigFile(path.join(rigDir, f)).case)
    .filter((c) => !pokesControl(c) && checksOf(c).length > 0);
  let worst = 0;
  for (const c of cases) {
    it(c.name + (c.device ? ` (${c.device.join(',')})` : ''), () => {
      const trace = play(c);
      for (const check of checksOf(c)) {
        if (check.kind === 'matches-table') {
          const want = readF32(fs.readFileSync(path.join(rigDir, String(check.file))));
          const got = trace.out.slice(check.blocks?.[0] ?? 0, check.blocks?.[1] ?? trace.out.length).flat();
          expect(got.length).toBe(want.length);
          const d = Math.max(...got.map((v, i) => Math.abs(v - want[i]!)));
          worst = Math.max(worst, d);
          expect(d, `${String(check.file)} differs by ${d}`).toBeLessThanOrEqual(Math.max(Number(check.atol), ATOL));
        } else {
          expect(evaluate(trace, check, rigDir), check.kind).toBeNull();
        }
      }
    });
  }
  it('the largest difference to the reference tables stays small', () => {
    console.log(`peer voice: ${cases.length} cases, largest table difference ${worst}`);
    expect(worst).toBeLessThanOrEqual(ATOL);
  });
});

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
