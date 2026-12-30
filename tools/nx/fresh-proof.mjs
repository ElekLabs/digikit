// The supported way to run named device targets for real after a foundation change that alters behaviour the tests rely on
// (docs/TESTING.md "Foundations"): `mise run test:fresh -- PROJECT:TARGET [PROJECT:TARGET ...]`.
// It sets DIGI_FRESH_PROOF to a new value for the run. That variable is an input of every device key (device-test-keys.mjs
// DEVICE_COMMON), so each named target gets a key no cache holds and runs; their builds replay as usual. Only the named targets run: the salt
// reaches no other target, and the next plain run keys as before.
// The pairs run in one `nx run-many` (the gate's own `invocations`, which splits a call whenever the cross product of its targets and
// projects would add a task), so the builds happen once and the device runs go in parallel within the emulator slots.
import { spawnSync } from 'node:child_process';
import { realpathSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { deviceParallel, emulatorBudget, workCores } from './resources.mjs';
import { invocations, loadProjects } from './gate-selection.mjs';

const DEVICE_RUN = /^[^:\s]+:test-device(--[\w-]+)?$/;

// The `nx` argument lists that run exactly `targets` ("PROJECT:TARGET"), or the targets that are no device run.
export const freshPlan = (targets, projects, parallel) => {
  const bad = targets.filter((t) => !DEVICE_RUN.test(t));
  if (!targets.length || bad.length) return { bad, calls: [] };
  const pairs = [...new Set(targets)].map((t) => ({
    project: t.slice(0, t.indexOf(':')),
    target: t.slice(t.indexOf(':') + 1),
  }));
  return { bad, calls: invocations(pairs, projects).map((call) => [...call, `--parallel=${parallel}`]) };
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
  const targets = process.argv.slice(2);
  const projects = targets.length ? loadProjects(root) : [];
  const { bad, calls } = freshPlan(
    targets,
    projects,
    deviceParallel(emulatorBudget(workCores(), process.env.DIGI_BUDGET)),
  );
  if (!calls.length) {
    console.error(
      `usage: mise run test:fresh -- PROJECT:TARGET...   (a device run: core/runtime-boot-tests:test-device--boot-restart--dt2)${bad.length ? `\nnot a device run target: ${bad.join(', ')}` : ''}`,
    );
    process.exit(2);
  }
  const salt = `${Date.now()}-${process.pid}`;
  for (const call of calls) {
    console.log(`fresh proof ${call.join(' ')} (DIGI_FRESH_PROOF=${salt})`);
    const done = spawnSync('node', ['tools/nx/nx.mjs', ...call], {
      cwd: root,
      stdio: 'inherit',
      env: { ...process.env, DIGI_FRESH_PROOF: salt },
    });
    if (done.status !== 0) process.exit(done.status ?? 1);
  }
}
