// The seam from a test file to the SHARC rig: Node makes the plans, `dsp-motion` plays and measures them.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, expect, it } from 'vitest';

const root = fileURLToPath(new URL('../../..', import.meta.url));
const run = (command: string, args: string[], env: NodeJS.ProcessEnv = process.env) =>
  execFileSync(command, args, { cwd: root, env, stdio: ['ignore', 'pipe', 'inherit'] });

let dir: string;
let cores: Record<string, string>;
beforeAll(() => {
  dir = mkdtempSync(path.join(tmpdir(), 'dsp-test-'));
  const file = path.join(dir, 'cores.json');
  run('uv', ['run', 'python', '-m', 'tools.devtools.verify_build', 'cores', '--env-out', file]);
  cores = JSON.parse(readFileSync(file, 'utf8')) as Record<string, string>;
});
afterAll(() => rmSync(dir, { recursive: true, force: true }));

it('moves every parameter by the baseline and runs each case of the module test by itself', () => {
  const motion = 'run --quiet --release --locked --offline -p dsp-quality --bin dsp-motion --';
  const args = `tools/nx/rust-env.mjs -- cargo ${motion} --quick --emit json test/dyn-fx-gain --out`;
  run('node', [...args.split(' '), dir], {
    ...process.env,
    ...cores,
    PATCHKIT_MODULES: path.join(root, 'tests/fixtures/modules'),
  });
  const set = JSON.parse(readFileSync(path.join(dir, 'baseline.json'), 'utf8')) as {
    reports: { notRun: string[]; tests: unknown[]; outcomes: { check: string; knob: string }[] }[];
  };
  const report = set.reports[0]!;

  expect(report.notRun).toEqual([]);
  // the gain fixture's other file, the law, has plays of its own: they ran on the same first device
  const tests = report.tests as { test: string; status: string }[];
  expect(tests.filter((one) => one.test === 'Gain')).toEqual(
    ['gain 1 keeps the level', 'move Gain', 'check'].map((name): unknown =>
      expect.objectContaining({ test: 'Gain', name, status: 'pass', notes: [] }),
    ),
  );
  expect(tests.filter((one) => one.status !== 'pass')).toEqual([]);
  // the module's test moves a knob too: the outcomes are the baseline's alone
  const clicks = report.outcomes.filter((outcome) => outcome.check === 'Click');
  expect(clicks.map((outcome) => outcome.knob).toSorted()).toEqual(['Gain', 'MIX (runtime)']);
});
