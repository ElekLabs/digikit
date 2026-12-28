// `mise run test:changed`: what an agent runs while iterating, with nothing to judge (docs/TESTING.md "test:changed").
// 1. The affected lint, type and format tasks, and the affected quick tests of the changed folders (`gate.mjs --level changed`;
//    local-tests.mjs) against DIGI_GATE_BASE (default origin/main). The other affected quick tests are left to CI.
// 2. The device runs the merge gate would pick for the same change (the primary device, as test-subset.mjs), planned and
//    preflighted, not run: the primary-device runs print as one `pnpm nx:pilot run-many` command (10 or more: no command, they are the gate's); what only the merge gate adds (device-specific device runs of other devices, the basic device check) prints as one information line.
import { execFile, spawnSync } from 'node:child_process';
import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { DEVICE_RUN_LIMIT } from './device-ready.mjs';
import { configsOf, preflight, problemLine, workspaceFacts } from './rig-preflight.mjs';
import { deviceOfLeaf, primaryDevice } from './primary-device.mjs';
import { stopOnGateError } from './gate-context.mjs';
import { LEVELS } from './gate.mjs';
import { BY_FOLDER } from './local-tests.mjs';
import { readExplain } from './explain.mjs';
import { diffArgs } from './lock-touched.mjs';
import { levelNameOf } from './test-levels.mjs';
import { baseSelection, DEVICE_CHECK_BASIC, invocations, loadProjects, selectedPairs } from './test-subset.mjs';

const idOf = (p) => `${p.project}:${p.target}`;

// The one command for a set of pairs (`invocations` makes one call per target when the cross product is not exact; they join with &&).
export const commandOf = (pairs, projects) =>
  invocations(pairs, projects)
    .map((call) => `pnpm nx:pilot ${call.join(' ')}`)
    .join(' && ');

/**
 * The affected tasks of level integration that `test:changed` does not run, as `{ project, target }` pairs. `affected`: the task ids
 * (`project:target`) of plain `nx affected` for the integration targets (`affectedIntegration`, no cut: the device selection's cut of host-proven files is right for device tests and wrong here); `ran`: the targets this command runs (the `changed` level).
 * A hermetic crate's `rust-tests` is level test and runs here, so the level is read per project with its tags.
 */
export const unrunIntegration = ({ affected, projects, ran = LEVELS.changed.targets }) => {
  const tags = new Map(projects.map((p) => [p.name, p.tags ?? []]));
  return [...affected]
    .map((id) => ({ project: id.slice(0, id.indexOf(':')), target: id.slice(id.indexOf(':') + 1) }))
    .filter(({ project, target }) => tags.has(project) && !ran.includes(target))
    .filter(({ project, target }) => levelNameOf(project, target, tags.get(project)) === 'integration');
};

/**
 * The task ids of the integration targets that plain `nx affected` reaches against `base` (one query, no cut), or null when the query fails:
 * the caller says so and never reads that as "none". `run`: the spawn, replaceable by a fake.
 */
export const affectedIntegration = async (root, base, head, run = execFileStatus) => {
  const dir = mkdtempSync(join(tmpdir(), 'unrun-'));
  const file = join(dir, 'affected.json');
  try {
    const done = await run(
      'node',
      [
        'tools/nx/nx.mjs',
        'affected',
        ...diffArgs(base, head, root),
        '-t',
        LEVELS.integration.targets.join(','),
        `--explain=${file}`,
      ],
      { cwd: root, maxBuffer: 1 << 28 },
    );
    if (done.status !== 0) return null;
    return new Set(Object.keys(readExplain(file).affected ?? {}));
  } catch {
    return null;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};

// The exit status of a child process, without blocking: the query runs beside the gate's tasks.
const execFileStatus = (command, args, options) =>
  new Promise((done) => {
    execFile(command, args, options, (error) =>
      done({ status: error ? (typeof error.code === 'number' ? error.code : 1) : 0 }),
    );
  });

/**
 * The device plan from the gate's pairs for this change. `now`: the device runs of the primary device (and the conformance tasks), the proof an
 * iteration needs. `merge`: what only the merge gate adds (device-specific device runs of other devices, the basic device check), as information.
 * The rig preflight covers all of them. Returns `{ now, merge, deviceRuns, problems }`; `merge` is `{ deviceRuns: string[], basicCheck: boolean }`.
 */
export const devicePlan = ({
  pairs,
  primary,
  projects,
  facts,
  integration = /** @type {{ project: string, target: string }[] | null} */ ([]),
}) => {
  const other = (p) =>
    p.project === DEVICE_CHECK_BASIC.project || (deviceOfLeaf(p.target) && deviceOfLeaf(p.target) !== primary);
  const now = pairs.filter((p) => !other(p));
  const later = pairs.filter(other);
  const { deviceRuns, problems } = preflight(pairs.map(idOf), configsOf(projects), facts);
  return {
    now: now.length ? commandOf(now, projects) : '',
    nowRuns: now.filter((p) => p.target.startsWith('test-device')).length,
    merge: {
      deviceRuns: later.filter((p) => p.project !== DEVICE_CHECK_BASIC.project).map(idOf),
      basicCheck: later.some((p) => p.project === DEVICE_CHECK_BASIC.project),
    },
    deviceRuns,
    problems,
    // `integration`: the pairs, or null when the query failed.
    integration:
      integration === null
        ? null
        : { ids: integration.map(idOf), command: integration.length ? commandOf(integration, projects) : '' },
  };
};

// The printed lines of a plan: the preflight line (problems listed), the command to run now, what the merge gate adds.
export const planLines = (plan) => {
  const { deviceRuns, basicCheck } = plan.merge;
  const extra = [
    ...(deviceRuns.length
      ? [
          `${deviceRuns.length} other-device runs (${deviceRuns.slice(0, 4).join(' ')}${deviceRuns.length > 4 ? ' ...' : ''})`,
        ]
      : []),
    ...(basicCheck ? ['the basic device check'] : []),
  ];
  return [
    `test:changed: rig preflight: ${plan.deviceRuns.length} device runs, ${plan.problems.length} problems`,
    ...plan.problems.map((p) => `  ${problemLine(p)}`),
    ...(plan.nowRuns >= DEVICE_RUN_LIMIT
      ? [
          `test:changed: ${plan.nowRuns} device runs: they run once at the end with \`mise run test:all\`, when the PR is up to date and CI is green; name single tests meanwhile`,
        ]
      : plan.now
        ? ['test:changed: device proof now (primary device):', `  ${plan.now}`]
        : ['test:changed: no primary-device test selected']),
    ...(extra.length ? [`test:changed: at merge, the gate also runs: ${extra.join(' and ')}`] : []),
    ...(plan.integration === null
      ? [
          'test:changed: the affected integration tests could not be computed (nx affected failed); `mise run test:integration` runs them',
        ]
      : plan.integration?.ids.length
        ? [
            `test:changed: ${plan.integration.ids.length} affected integration tests not run here (information, not a failure): ${plan.integration.ids.slice(0, 6).join(' ')}${plan.integration.ids.length > 6 ? ' ...' : ''}`,
            `  to run exactly those: ${plan.integration.command}`,
          ]
        : ['test:changed: no affected integration test left unrun']),
  ];
};

// The gate's output reduced to what an iteration reads: one line on a pass, the failure blocks (from the first failed task to Nx's own summary
// line `nx: N ok, M failed`) on a failure. The run summary (profile, slowest tasks, trace, slots) is the gate's, for `mise run test`.
export const gateReport = (stdout, stderr, status) => {
  const lines = `${stdout}\n${stderr}`.split('\n');
  const ok = lines.filter((l) => l.startsWith('✔')).length;
  const note = lines.find((l) => l.startsWith(BY_FOLDER))?.slice(BY_FOLDER.length + 1);
  const narrowed = /^(\d+) test tasks here, (\d+) left to CI(; .*)?$/.exec(note ?? '');
  if (status === 0 && narrowed)
    return [
      `test:changed: ${narrowed[1]} test tasks passed, ${narrowed[2]} left to CI (mise run test runs them here)${narrowed[3] ?? ''}`,
    ];
  if (status === 0)
    return [`test:changed: unit and static tasks passed (${ok} tasks)`, ...(note ? [`test:changed: ${note}`] : [])];
  const from = lines.findIndex((l) => l.startsWith('✖'));
  const to = lines.findIndex((l, i) => i > from && /^nx: .*failed/.test(l));
  const block = from < 0 ? lines.slice(-40) : lines.slice(from, to < 0 ? undefined : to + 1);
  return [
    ...block,
    ...(note ? [`test:changed: ${note}`] : []),
    `test:changed: unit and static tasks FAILED (${ok} passed)`,
  ];
};

// The commit check's output reduced to one line: the subjects commitlint rejected (CI's commits job runs the same check; agent commits
// skip the commit-msg hook). `ahead`: commits between the base and HEAD, none means no check.
export const commitReport = (ahead, status, output) => {
  if (ahead === 0) return [];
  if (status === 0) return [`test:changed: ${ahead} commit message(s) pass commitlint`];
  const subjects = output
    .split('\n')
    .map((l) => /^⧗\s+input:\s*(.*)$/.exec(l)?.[1])
    .filter(Boolean);
  return [
    `test:changed: commit messages FAILED commitlint: ${subjects.length ? subjects.join(' | ') : output.trim().split('\n').slice(-3).join(' ')}`,
  ];
};

// The selection runs quietly: test-subset.mjs narrates it for people who ask (`mise run test:plan`).
const quiet = (fn) => {
  const log = console.log;
  console.log = () => {};
  try {
    return fn();
  } finally {
    console.log = log;
  }
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = resolve(fileURLToPath(import.meta.url), '../../..');
  const base = (process.env.DIGI_GATE_BASE ||= 'origin/main');
  // The integration query starts first and runs beside the gate's tasks; it is awaited only where its line prints.
  const pendingIntegration = affectedIntegration(root, base, process.env.DIGI_GATE_HEAD);
  const gate = spawnSync('node', ['tools/nx/gate.mjs', '--level', 'changed'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
    env: { ...process.env, DIGI_NX_TICKS: '1' }, // gateReport counts them
  });
  for (const line of gateReport(gate.stdout ?? '', gate.stderr ?? '', gate.status)) console.log(line);
  const count = spawnSync('git', ['rev-list', '--count', `${base}..HEAD`], { cwd: root, encoding: 'utf8' });
  const ahead = count.status === 0 ? Number(count.stdout) : 0;
  if (count.status !== 0)
    console.log(
      `test:changed: commit check skipped: cannot count commits ${base}..HEAD (${(count.stderr || 'git failed').trim().split('\n')[0]})`,
    );
  const lint =
    ahead > 0
      ? spawnSync('pnpm', ['exec', 'commitlint', '--from', base, '--to', 'HEAD'], { cwd: root, encoding: 'utf8' })
      : { status: 0, stdout: '', stderr: '' };
  for (const line of commitReport(ahead, lint.status ?? 1, `${lint.stdout}\n${lint.stderr}`)) console.log(line);
  const projects = loadProjects(root);
  const plans = quiet(() => {
    const { selection } = stopOnGateError(() => baseSelection(root, projects, { base }));
    return selectedPairs(projects, selection, { base }).pairs;
  });
  const plan = devicePlan({
    pairs: plans,
    primary: primaryDevice(root),
    projects,
    facts: workspaceFacts(root, projects),
    integration: await pendingIntegration.then((affected) =>
      affected ? unrunIntegration({ affected, projects }) : null,
    ),
  });
  for (const line of planLines(plan)) console.log(line);
  process.exit(gate.status || (lint.status ?? 1) || (plan.problems.length ? 1 : 0));
}
