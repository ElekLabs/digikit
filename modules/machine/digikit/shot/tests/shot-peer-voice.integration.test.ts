// The test files of SHOT (tests/dsp/*.dsp.ts) on the peer voice, src/voice/peer/shot.c: compiled for the host, played by
// tests/voice-host.c and judged by `dsp-motion --judge`, the judge of the rig's cases. The SHARC voice runs the same
// cases on the rig (rig.rig.test.ts). The peer voice is mono and puts out a note in its first block.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { planFor, type Load, type PlayCase, type Sample, type TestPlan } from '@digi/dsp-test';
import { loadTest } from '@digi/dsp-test/files';
import { parseFloatWav, wavBytes } from '@digi/signal';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { buildVoiceHost } from './build-voice-host.ts';

const module = path.join(import.meta.dirname, '..');
const root = path.join(module, '../../../..');
const tables = path.join(module, 'tests/dsp');
/** The peer voice computes in fixed point: it differs from the float32 tables in the last bits, about 1.3e-7. */
const TOLERANCE = 5e-7;
const PARAMETERS = [
  ['smp', 15, 0],
  ['start', 127, 0],
  ['end', 127, 127],
  ['play', 7, 3],
  ['pitch', 127, 64],
  ['loop', 127, 0],
  ['xfd', 127, 0],
] as const;
/** The words of a pool record that leave its entry unplayable. A closed entry is in the control words of the SHARC pool. */
const POKES = { 'not ready': [0, 0], 'bad format': [5, 2], empty: [2, 0] } as const;

/** What a recording does not show: words and costs of the SHARC voice. */
const SHARC_ONLY = new Set(['instructions', 'cursor', 'playhead']);

let directory = '';
let binary = '';

beforeAll(() => {
  directory = fs.mkdtempSync(path.join(os.tmpdir(), 'shot-voice-'));
  binary = buildVoiceHost(directory);
});

afterAll(() => fs.rmSync(directory, { recursive: true, force: true }));

const publish = (slot: number, sample: Sample, token: number) =>
  `pcm ${slot} ${sample.frames} ${sample.rate} ${token} ${path.join(tables, sample.file)}`;

function pool(samples: readonly Load[]): string[] {
  return samples.flatMap((load, k) => [
    publish(load.slot, load, 7 + k),
    ...(load.followedBy ? [publish(load.slot + 1, load.followedBy, 8 + k)] : []),
    ...(load.state && load.state !== 'closed' ? [`poke ${POKES[load.state].join(' ')}`] : []),
  ]);
}

/** The case as a script of the voice host; `blocks` is how much it renders. */
function script(c: PlayCase): { lines: string[]; blocks: number } {
  if (c.play.kind !== 'note') throw new Error(`${c.name} plays no note.`);
  const lines = pool(c.samples ?? []);
  let blocks = 0;
  const first = { kind: 'note', note: c.play.note, velocity: c.play.velocity } as const;
  c.steps.forEach((step, index) => {
    const event = step.event ?? (index === 0 ? first : undefined);
    const words = PARAMETERS.map(([, , fallback], i) => Math.round((step.values[i] ?? fallback) * 256));
    const params = (n: number) => {
      if (step.each) words[step.each.index] = Math.round(step.each.values[n]! * 256);
      lines.push(`params ${words.join(' ')}`);
    };
    params(0);
    if (event?.kind === 'note') lines.push(`note ${event.note} ${event.velocity ?? 100}`, 'trig');
    else if (event?.kind === 'strike') lines.push('trig');
    else if (event?.kind === 'replaced') lines.push(`poke 1 ${8 + (c.samples ?? []).findIndex((s) => s.slot === event.slot)}`);
    if (step.each)
      for (let n = 0; n < step.blocks; n++) {
        params(n);
        lines.push('render 1');
      }
    else lines.push(`render ${step.blocks}`);
    blocks += step.blocks;
  });
  return { lines, blocks };
}

/** The linear reader's table of the same name in ref/peer/, where the SHARC voice's finer reader makes the two differ. */
function peerTables(plan: TestPlan): TestPlan {
  const linear = (file: string) => {
    const peer = `ref/peer/${path.basename(file)}`;
    return fs.existsSync(path.join(tables, peer)) ? peer : file;
  };
  return {
    ...plan,
    cases: plan.cases.map((c) =>
      c.kind === 'play'
        ? { ...c, checks: c.checks.map((k) => (k.kind === 'matches-table' ? { ...k, file: linear(k.file) } : k)) }
        : c,
    ),
  };
}

/** Play `c` and write its recording into `dir`. */
function record(c: PlayCase, plan: TestPlan, dir: string): void {
  const { lines, blocks } = script(c);
  const text = execFileSync(binary, { timeout: 120_000, input: `${lines.join('\n')}\n`, encoding: 'utf8' });
  const rendered = text
    .trim()
    .split('\n')
    .map((line) => {
      const [, status, ...words] = line.split(' ');
      const bytes = new Uint8Array(new Uint32Array(words.map((w) => parseInt(w, 16))).buffer);
      return { status: Number(status), samples: Array.from(new Float32Array(bytes.buffer)) };
    });
  expect(rendered).toHaveLength(blocks);
  const ends = rendered.findIndex((block) => block.status & 1);
  fs.mkdirSync(dir);
  const sound = rendered.flatMap((block) => block.samples);
  fs.writeFileSync(path.join(dir, 'out.wav'), wavBytes(sound, 48000, 1));
  expect(parseFloatWav(fs.readFileSync(path.join(dir, 'out.wav'))).samples).toHaveLength(sound.length);
  const capture = {
    module: plan.module,
    device: plan.device,
    case: c.name,
    wav: 'out.wav',
    tolerance: TOLERANCE,
    ends: ends < 0 ? null : ends,
  };
  fs.writeFileSync(path.join(dir, 'capture.json'), JSON.stringify(capture));
}

const judge = (captures: string, plans: string) =>
  spawnSync(path.join(root, 'dist/bin/dsp-motion'), ['--judge', captures, '--plans', plans], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 16 * 1024 * 1024,
  });

/** Rewrite each recording as of a voice that never said that it ended; returns how many cases expect an end. */
function keepSounding(captures: string, plans: readonly TestPlan[]): number {
  let expecting = 0;
  for (const name of fs.readdirSync(captures)) {
    const manifest = path.join(captures, name, 'capture.json');
    const capture = JSON.parse(fs.readFileSync(manifest, 'utf8')) as { case: string };
    fs.writeFileSync(manifest, JSON.stringify({ ...capture, ends: null }));
    const of = plans.flatMap((plan) => plan.cases).find((c) => c.kind === 'play' && c.name === capture.case);
    if (of?.kind === 'play' && of.checks.some((check) => check.kind === 'voice-ends')) expecting++;
  }
  return expecting;
}

it('the peer voice passes the test files of the SHARC voice', async () => {
  const declared = {
    module: 'digikit/shot',
    device: 'st',
    kind: 'machine' as const,
    playsSamples: true,
    voice: { channels: 1 as const, delay: 0 },
    parameters: PARAMETERS.map(([name, max, fallback]) => ({
      name,
      min: 0,
      max,
      default: fallback,
      stepped: false,
      pitch: name === 'pitch',
    })),
  };
  const plans = await Promise.all(
    ['shot', 'playback'].map(async (name) => peerTables(planFor(await loadTest(path.join(tables, `${name}.dsp.ts`)), declared, false))),
  );
  const captures = path.join(directory, 'captures');
  fs.mkdirSync(captures);
  let count = 0;
  let judgeable = 0;
  for (const plan of plans)
    for (const c of plan.cases)
      // the pool's control words, which close an entry, are of the SHARC voice alone
      if (c.kind === 'play' && !c.samples?.some((s) => s.state === 'closed')) {
        record(c, plan, path.join(captures, String(count++)));
        if (c.checks.some((check) => !SHARC_ONLY.has(check.kind))) judgeable++;
      }
  const file = path.join(directory, 'plans.json');
  fs.writeFileSync(file, JSON.stringify(plans));
  const judged = judge(captures, file);
  expect(judged.status, `${judged.stdout}${judged.stderr}`).toBe(0);
  expect(judged.stdout.match(/^PASS /gm)?.length).toBe(judgeable);
  // the same recordings of a voice that keeps sounding: every case that expects an end must fail
  const expecting = keepSounding(captures, plans);
  const kept = judge(captures, file);
  expect(kept.stdout.match(/^ {2}voice-ends: the voice never ended$/gm)?.length ?? 0, kept.stdout).toBe(expecting);
  expect(expecting).toBeGreaterThan(0);
}, 600_000);
