// Whether a launch of many device tests may start: the branch is ready for the device gate (docs/TESTING.md "A big device run").
import { spawnSync } from 'node:child_process';
import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { pidAlive } from './resources.mjs';

export const DEVICE_RUN_LIMIT = 10;
const MAIN_MAY_BE_MISSING_S = 24 * 3600;

// The device runs a launch names, from its targets and projects; Infinity when the names don't say. A per-file target
// (`test-device--<file>--<dev>`) is one run, as its name is unique; `test-device--<dev>` is one run per project.
export function namedDeviceRuns(targets, projects) {
  const listed = projects.length > 0 && !projects.some((p) => /[*!~]|^tag:/.test(p));
  let count = 0;
  for (const target of targets) {
    if (!/^test-device|^device$|-device-check$/.test(target)) continue;
    const leaf = /^test-device(?:-full|-all-modules)?--(.+--)?(?:dt2|dn2|st)$/.exec(target);
    if (!leaf || !listed) return Infinity;
    count += leaf[1] ? 1 : projects.length;
  }
  return count;
}

// Why `count` device tests may not start, or undefined. `facts` are read only as far as the first unmet condition. With `checks`
// (level `all`, which leaves to CI what CI runs) the branch must be ready whatever the count, and each of those checks passed.
export function refusal(count, facts, env, now = Date.now() / 1000, checks) {
  if (env.DIGI_DEVICE_RUN_OK?.trim() || (!checks && count < DEVICE_RUN_LIMIT)) return undefined;
  const named = `up to ${DEVICE_RUN_LIMIT - 1}`;
  const what = checks ? 'test:all does not repeat what CI ran' : 'a run of many device tests';
  const instead = checks
    ? `Without it: \`mise run test\` for the quick checks, \`mise run test:integration -- --with-ci\` for the integration tests, and ${named} named device tests.`
    : `To test your change now, name ${named} tests.`;
  const no = (why, next) => `Refused: ${what}, but ${why}.\n${next}, then run this again. ${instead}`;
  try {
    if (facts.dirty()) return no('tracked files have uncommitted changes', 'Commit them, push, wait for CI');
    const untracked = checks ? facts.untracked() : [];
    if (untracked.length)
      return no(
        `CI never saw these untracked files: ${untracked.join(', ')}`,
        'Commit or remove them, push, wait for CI',
      );
    if (facts.onMain()) return undefined;
    const head = facts.head();
    const pr = facts.prs().find((p) => p.headRefOid === head);
    if (!pr) return no('no open PR has HEAD as its head', 'Push, open a PR (a draft counts), wait for CI');
    const missing = facts.oldestMissingFromMain();
    if (missing !== undefined && now - missing > MAIN_MAY_BE_MISSING_S)
      return no('the branch misses commits of origin/main over 24 hours old', 'Merge origin/main, push, wait for CI');
    const failed = facts.checksNotPassed(pr.number, checks);
    if (failed.length) return no(`CI isn't green on this commit yet (${failed.join(', ')})`, 'Push, wait for CI');
    return undefined;
  } catch (error) {
    return no(`GitHub can't be reached (${error.message.trim().split('\n')[0]})`, 'Wait until it can');
  }
}

// Why a passed CI of HEAD says nothing about this run, or undefined. Asked after `refusal` allowed it.
export function ciGap(facts, env) {
  if (env.DIGI_DEVICE_RUN_OK?.trim()) return 'DIGI_DEVICE_RUN_OK is set, so CI was not asked';
  if (facts.onMain()) return undefined;
  const head = facts.head();
  const pr = facts.prs().find((p) => p.headRefOid === head);
  return pr?.baseRefName === 'main' ? undefined : "the PR's base is not main, so CI compared with another branch";
}

// The facts of the checkout `cwd`, from git and gh. `run(file, args)` returns stdout and throws when the command fails.
export function factsFrom(run) {
  let commit; // read once: the commit that was checked is the one a run reports
  const git = (...args) => run('git', args).trim();
  const gh = (...args) => JSON.parse(run('gh', args));
  return {
    onMain: () => {
      try {
        git('merge-base', '--is-ancestor', 'HEAD', 'origin/main');
        return true;
      } catch {
        return false;
      }
    },
    dirty: () => git('status', '--porcelain', '--untracked-files=no') !== '',
    untracked: () => git('ls-files', '--others', '--exclude-standard').split('\n').filter(Boolean),
    head: () => (commit ??= git('rev-parse', 'HEAD')),
    prs: () => gh('pr', 'list', '--state', 'open', '--limit', '500', '--json', 'number,headRefOid,baseRefName'),
    oldestMissingFromMain: () => {
      git('fetch', '--quiet', 'origin', 'main');
      const times = git('log', '--first-parent', '--format=%ct', 'HEAD..origin/main').split('\n').filter(Boolean);
      return times.length ? Math.min(...times.map(Number)) : undefined;
    },
    checksNotPassed: (number, names) => {
      const required =
        names ??
        gh('api', 'repos/{owner}/{repo}/rules/branches/main')
          .filter((rule) => rule.type === 'required_status_checks')
          .flatMap((rule) => rule.parameters.required_status_checks.map((check) => check.context));
      if (!required.length) return ['no required check found'];
      const checks = gh('pr', 'checks', String(number), '--json', 'name,bucket');
      return required.filter((name) => !checks.some((c) => c.name === name && c.bucket === 'pass'));
    },
  };
}

// `gh pr checks` exits non-zero for a pending or failed check and still prints its JSON list.
const runIn = (cwd, env) => (file, args) => {
  const done = spawnSync(file, args, { cwd, env, encoding: 'utf8', timeout: 30_000 });
  if (done.error) throw done.error;
  if (done.status === 0 || done.stdout.startsWith('[')) return done.stdout;
  if (done.stderr.includes('no checks reported')) return '[]';
  throw new Error(`${file}: ${done.stderr}`);
};

// The one check of a launch: the refusal to print, or undefined. An exception of Em's goes into the run's record; a parent
// that already checked (DIGI_DEVICE_CHECKED, its pid) covers the launches it starts. With `checks` it always asks (refusal).
export function deviceGate(count, env = process.env, cwd = process.cwd(), checks, facts = factsOf(cwd, env)) {
  const reason = env.DIGI_DEVICE_RUN_OK?.trim();
  const dir = env.DIGI_TRACE_DIR ?? env.DIGI_RUN_DIR ?? `${cwd}/out/runs/nx/exception-${process.pid}`;
  if (count >= DEVICE_RUN_LIMIT && reason) {
    mkdirSync(dir, { recursive: true });
    writeFileSync(`${dir}/device-run-ok.json`, `${JSON.stringify({ reason })}\n`);
  }
  const parent = Number(env.DIGI_DEVICE_CHECKED);
  if (!checks && parent > 0 && pidAlive(parent)) return undefined;
  const refused = refusal(count, facts, env, undefined, checks);
  if (!refused) env.DIGI_DEVICE_CHECKED = String(process.pid);
  return refused;
}

/** The facts of the checkout `cwd` as they are now. */
export const factsOf = (cwd = process.cwd(), env = process.env) => factsFrom(runIn(cwd, env));

// `node tools/nx/device-ready.mjs TARGETS [PROJECTS]`: the check of a launch of those, for a task that must be refused before
// it starts other work (module:check). Starts nothing.
if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [targets = '', projects = ''] = process.argv.slice(2);
  const count = namedDeviceRuns(targets.split(','), projects.split(',').filter(Boolean));
  const refused = deviceGate(count);
  if (refused) console.error(`device-ready: ${refused}`);
  else if (count >= DEVICE_RUN_LIMIT) console.log('device-ready: allowed');
  process.exitCode = refused ? 2 : 0;
}
