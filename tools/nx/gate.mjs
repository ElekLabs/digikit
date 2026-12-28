// Scheduling policy only: native Nx still owns task dependencies and cache inputs.
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, realpathSync } from 'node:fs';
import { basename, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { newTally, overlapOutcome, overlapPlan, runChain, runWithPrebuild, tallyLine } from './gate-overlap.mjs';
import { parseGraph } from './heavy-tasks.mjs';
import { readRuns, report, retrySummary, traceSummary } from './gate-history.mjs';
import { readTestFiles, unusedDspLines } from './gate-history/tests.mjs';
import { changedObjects, objectChangeMessage, objectState } from './object-state.mjs';
import { readAuditComparison, readAuditMode, readAuditRecording } from './gate-read-audit.mjs';
import { gateTestTargets, levelNameOf } from './test-levels.mjs';
import { PgoWorkspace } from '../devtools/pgo/pgo-workspace.mjs';
import { passedGates, runMeta, wholeRecord, writeOutcome, writeSelection } from './selection-record.mjs';
import { gatedHead } from './reprove.mjs';
import { diffArgs } from './lock-touched.mjs';
import { parseShard } from './shard.mjs';
import { closingLines, detailsWriter, NARRATION, PASSED_TASK_LINE } from './failures.mjs';
import { asksExplain, explainOnly, refusalOf, renderCommand, shardCommand } from './gate-command.mjs';
import { planShard, readDurations } from './shard-plan.mjs';

// The merge gate: builds and checks that have no level, then every test target of the table in test-levels.mjs that has a
// level and no `gate` reason. (`rust-tests` has no table entry: its level depends on the crate.)
const MERGE_TARGETS = [
  'lint',
  'fmt-check',
  'rust-fmt',
  'rust-clippy',
  'typecheck',
  'check',
  'build:ui',
  'rust-tests',
  'port-verify',
  'pack',
  'device-images',
  'python-checks',
  ...gateTestTargets(),
];

export const TIERS = {
  changed: {
    targets: [
      'lint',
      'fmt-check',
      'rust-fmt',
      'rust-clippy',
      'typecheck',
      'test-host',
      'python-checks',
      'objects-check',
      'catalog-check',
      'repo-check',
    ],
    access: 'rw',
    narrow: false,
    // The cached Rust unit tests (tag `rust-cached`) as a second command: a replay when their inputs did not change.
    cachedRustTests: true,
  },
  // The merge tier selects device tests by ownership (tools/nx/test-subset.mjs `--gate`, docs/TESTING.md "Nx gate"):
  // `affected` runs every target below except `test-device` and `test-conformance`; `--all-affected` puts them back (the old selection).
  merge: { targets: MERGE_TARGETS, access: 'rw', narrow: false, pgo: true, ownedDevice: true },
  full: {
    targets: [
      ...MERGE_TARGETS.filter((target) => !['test-conformance', 'test-dsp-conformance', 'stock'].includes(target)),
      'test-conformance-all-modules',
      'test-dsp-conformance-all-modules',
      'stock-all-modules',
      'test-device-full',
      'tier-sweep',
      'dt2-tier-sweep',
    ],
    access: 'rw',
    narrow: false,
    runMany: true,
    pgo: true,
    // test:full always runs for real: DIGIKIT_TIER=full for every task and no cache replay
    env: { DIGIKIT_TIER: 'full' },
    skipCache: true,
  },
};

// The levels (docs/TESTING.md "Levels"): `all` is the merge gate; the others select the targets of their level, taken from
// tools/nx/test-levels.mjs. A target of no level (build, pack, check) runs only in `all`; the static checks of `changed` (lint, format, clippy, types) run in `test` too.
const STATIC_CHECKS = TIERS.changed.targets.filter((t) => !levelNameOf('', t) && t !== 'test-host');
const OF_LEVEL = (level) => MERGE_TARGETS.filter((t) => levelNameOf('', t) === level);
const E2E_TARGETS = OF_LEVEL('e2e');
// The root project's lint, with the repo-wide checks it depends on (project.json `workspace:lint`).
export const WORKSPACE_LINT = ['run', 'workspace:lint'];
export const LEVELS = {
  all: TIERS.merge,
  // rust-tests (level test) runs as the cached second command: the crates marked hermetic in tools/nx/cargo.mjs.
  test: {
    ...TIERS.changed,
    targets: [...STATIC_CHECKS, ...OF_LEVEL('test').filter((t) => t !== 'rust-tests')],
  },
  // `test:changed` runs the same static checks as `test`, and of the affected quick tests those of the changed folders (local-tests.mjs).
  changed: {
    ...TIERS.changed,
    targets: [...STATIC_CHECKS, ...OF_LEVEL('test').filter((t) => t !== 'rust-tests')],
    byFolder: true,
  },
  integration: { targets: OF_LEVEL('integration'), access: 'rw', narrow: false },
  e2e: { targets: E2E_TARGETS, access: 'rw', narrow: false, pgo: true, ownedDevice: true },
};
// `e2e --all`: every e2e target on every project, the device tests included, without `affected`.
LEVELS['e2e-all'] = { ...LEVELS.e2e, ownedDevice: false, runMany: true };

// The extra Nx flags of a tier that always runs for real (the full tier).
export const fullTierFlags = (tier) => ({ flags: tier?.skipCache ? ['--skip-nx-cache'] : [], env: tier?.env ?? {} });

// Whether the tier's device tests are selected by ownership and not by `affected` (the tier says so and `--all-affected` is not given).
export const deviceByOwnership = (tier, allAffected) => Boolean(tier?.ownedDevice) && !allAffected;

// The gate's emulators (daemons and coupled-run) use the per-device PGO profile of DN2 and DT2. The read is informational: any failure (a stale
// Cargo.lock, a missing generated core, a read past PGO_READ_TIMEOUT_MS, which bounds all of it) is the state `unknown` with its reason, never an error of the gate.
const PGO_READ_TIMEOUT_MS = 60_000;
export function pgoRead(device, workspace = () => PgoWorkspace.forHost({ deadlineMs: PGO_READ_TIMEOUT_MS })) {
  try {
    const found = workspace().resolver.check(device);
    if (found.status === 'ok') return { state: 'ok', detail: '' };
    return { state: found.status, detail: found.detail.replace(/^changed: /, '') };
  } catch (error) {
    return { state: 'unknown', detail: String(error.message || error) };
  }
}

// Prints one line per device before the first task; returns the warning lines to repeat at the end.
export function pgoReport(read = pgoRead, env = process.env, current = console.log) {
  if (env.DIGI_EMU_PGO === '0') {
    console.log('gate: PGO off (DIGI_EMU_PGO=0); daemons and coupled-run build without PGO');
    return [];
  }
  const warnings = [];
  for (const device of ['dn2', 'dt2']) {
    let result;
    try {
      result = read(device);
    } catch (error) {
      result = { state: 'unknown', detail: String(error.message || error) };
    }
    const { state, detail } = result;
    const note = detail ? ` (${detail})` : '';
    if (state === 'ok') current(`gate: PGO ${device}: current; daemons and coupled-run use the profile`);
    else if (state === 'stale') {
      console.log(`gate: PGO ${device}: stale${note}; daemons and coupled-run use the newest profile`);
      warnings.push(
        `WARNING: PGO ${device} profile is stale${note}.`,
        '  Affected: daemons and coupled-run use the newest stored profile (slightly less tuned).',
        `  Retrain: mise run perf:pgo:${device}`,
      );
    } else if (state === 'missing') {
      console.log(`gate: PGO ${device}: missing${note}; daemons and coupled-run builds fail`);
      warnings.push(
        `WARNING: PGO ${device} profile is missing${note}.`,
        '  Affected: daemons and coupled-run builds fail (set DIGI_EMU_PGO=0 to build without PGO).',
        `  Retrain: mise run perf:pgo:${device}`,
      );
    } else console.log(`gate: PGO ${device}: status unknown${note}`);
  }
  for (const line of warnings) console.log(line);
  return warnings;
}

// `nx affected` arguments for the gate's diff: `--base` DIGI_GATE_BASE, and `--head` DIGI_GATE_HEAD when set (a plan replay builds
// synthetic commits; without it Nx diffs the working tree against the merge base).
export const baseArgs = (env = process.env) => diffArgs(env.DIGI_GATE_BASE, env.DIGI_GATE_HEAD, process.cwd());

// The process groups of the commands now running. Every command runs in its own group, so the gate can stop a command and what it
// started (Nx, the emulators) with one signal, and a signal to the gate itself can reach all of them.
const activeGroups = new Set();
const drainWaiters = [];

export function stopActive(name = 'SIGTERM') {
  for (const pid of activeGroups) {
    try {
      process.kill(-pid, name);
    } catch {
      /* the group is already gone */
    }
  }
}

// A SIGINT or SIGTERM to the gate signals every running command's group, waits for them to end (SIGKILL after `grace` ms), and exits
// with the conventional 128 + signal number. A gate that exits any other way (a throw) leaves no group running either.
export function installShutdown({ proc = process, exit = (code) => process.exit(code), grace = 20000 } = {}) {
  const numbers = { SIGINT: 2, SIGTERM: 15 };
  let stopping = false;
  const handlers = Object.keys(numbers).map((name) => {
    const handler = () => {
      if (stopping) return;
      stopping = true;
      stopActive(name);
      const finish = () => exit(128 + numbers[name]);
      if (!activeGroups.size) return finish();
      const timer = setTimeout(() => {
        stopActive('SIGKILL');
        finish();
      }, grace);
      drainWaiters.push(() => {
        clearTimeout(timer);
        finish();
      });
    };
    proc.on(name, handler);
    return [name, handler];
  });
  const onExit = () => stopActive('SIGKILL');
  proc.on('exit', onExit);
  return () => {
    for (const [name, handler] of handlers) proc.off(name, handler);
    proc.off('exit', onExit);
  };
}

// Runs a command to its end and gives its exit status. With a tag its output is read line by line and each line
// gets the `[tag] ` prefix, so two commands that run at once stay readable; without one it inherits the terminal.
// `onLine` sees each output line. The command runs in its own process group: when `signal` aborts, the group gets SIGTERM (Nx and the
// emulators shut down through their own handlers); a signal to the gate is passed on by installShutdown.
export function spawnTagged(file, fileArgs, env, tag, { signal, onLine, hideTicks, divert } = {}) {
  const prefix = tag ? `[${tag}] ` : '';
  const shown = (l) => !(hideTicks && PASSED_TASK_LINE.test(l)) && !divert?.(prefix + l);
  return new Promise((done, fail) => {
    const child = spawn(file, fileArgs, {
      stdio: tag || hideTicks ? ['inherit', 'pipe', 'pipe'] : 'inherit',
      env,
      detached: true,
    });
    child.on('error', fail);
    if (child.pid) activeGroups.add(child.pid);
    const forget = () => {
      activeGroups.delete(child.pid);
      if (!activeGroups.size) for (const wake of drainWaiters.splice(0)) wake();
    };
    child.on('error', forget);
    if (signal) {
      const stopGroup = () => {
        try {
          process.kill(-child.pid, 'SIGTERM');
        } catch {
          /* the group is already gone */
        }
      };
      if (signal.aborted) stopGroup();
      else signal.addEventListener('abort', stopGroup, { once: true });
    }
    if (tag || hideTicks) {
      for (const [stream, out] of [
        [child.stdout, process.stdout],
        [child.stderr, process.stderr],
      ]) {
        let rest = '';
        stream.setEncoding('utf8');
        stream.on('data', (chunk) => {
          const lines = (rest + chunk).split('\n');
          rest = lines.pop();
          if (onLine) for (const l of lines) onLine(l);
          const kept = lines.filter(shown);
          if (kept.length) out.write(kept.map((l) => `${prefix}${l}\n`).join(''));
        });
        stream.on('end', () => {
          if (rest) {
            onLine?.(rest);
            if (shown(rest)) out.write(`${prefix}${rest}\n`);
          }
        });
      }
    }
    child.on('close', (status) => {
      forget();
      done(status ?? 1);
    });
  });
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  let args = process.argv.slice(2);
  let allAffected = false;
  let wide = false;
  let allDevices = false;
  // The last --level wins, so `mise run test:plan -- --level test` overrides the task's own.
  let levelName;
  for (let i = 0; i < args.length;) {
    const inline = args[i].startsWith('--level=');
    if (inline || args[i] === '--level') {
      levelName = inline ? args[i].slice('--level='.length) : args[i + 1];
      args.splice(i, inline ? 1 : 2);
    } else i++;
  }
  // `--shard N/M` (or DIGI_GATE_SHARD): run only shard N of M of the selected tasks (tools/nx/shard.mjs; docs/TESTING.md "CI shards").
  // `--durations FILE` (or DIGI_GATE_DURATIONS): recorded task times to balance by, an nx-profile.json or a JSON object of seconds.
  const takeFlag = (name) => {
    const at = args.findIndex((arg) => arg === name || arg.startsWith(`${name}=`));
    if (at < 0) return undefined;
    const inline = args[at].startsWith(`${name}=`);
    const value = inline ? args[at].slice(name.length + 1) : args[at + 1];
    args.splice(at, inline ? 1 : 2);
    return value;
  };
  const shardText = takeFlag('--shard') ?? process.env.DIGI_GATE_SHARD;
  const durationsFile = takeFlag('--durations') ?? process.env.DIGI_GATE_DURATIONS;
  let shard;
  if (shardText) {
    try {
      shard = parseShard(shardText);
    } catch (error) {
      console.error(`gate: ${error.message}`);
      process.exit(2);
    }
  }
  const tierIndex = args.findIndex((arg) => arg === '--tier' || arg.startsWith('--tier='));
  let tier;
  let tierName;
  let tierCommand;
  if (tierIndex >= 0 || levelName) {
    let name = levelName;
    if (tierIndex >= 0) {
      const inline = args[tierIndex].startsWith('--tier=');
      name = inline ? args[tierIndex].slice('--tier='.length) : args[tierIndex + 1];
      args.splice(tierIndex, inline ? 1 : 2);
    }
    if (tierIndex < 0 && name === 'e2e' && args.includes('--all')) {
      name = 'e2e-all';
      args = args.filter((arg) => arg !== '--all');
    }
    tierName = name;
    tier = (tierIndex >= 0 ? TIERS : LEVELS)[name];
    if (!tier) {
      console.error(`gate: unknown ${tierIndex >= 0 ? 'tier' : 'level'} ${name}`);
      process.exit(2);
    }
    allAffected = args.includes('--all-affected');
    args = args.filter((arg) => arg !== '--all-affected');
    wide = args.includes('--wide');
    args = args.filter((arg) => arg !== '--wide');
    allDevices = args.includes('--all-devices');
    args = args.filter((arg) => arg !== '--all-devices');
    process.env.DIGI_GATE_BASE ||= 'origin/main'; // the local main branch is stale in lanes; origin/main is what a PR merges into
    const targets = deviceByOwnership(tier, allAffected)
      ? tier.targets.filter((t) => t !== 'test-device' && t !== 'test-conformance').join(',')
      : tier.targets.join(',');
    tierCommand = {
      verb: tier.runMany ? 'run-many' : 'affected',
      diff: tier.runMany ? [] : baseArgs(),
      targets: targets.split(','),
      flags: args,
    };
  }
  const refusal = refusalOf(args, { runMany: Boolean(tier?.runMany) });
  if (refusal) {
    console.error(refusal);
    process.exit(2);
  }
  const explain = asksExplain(args);
  // `--reprove-from [commit]` (only with --explain): the head a passed device gate ran on (outcome.json, selection-record.mjs); without a commit
  // the newest passed one that is an ancestor of HEAD. test-subset.mjs reports what main's changes since add to it.
  let reproveFrom;
  const reproveAt = args.indexOf('--reprove-from');
  if (reproveAt >= 0) {
    const asked = args[reproveAt + 1] && !args[reproveAt + 1].startsWith('-') ? args[reproveAt + 1] : undefined;
    args.splice(reproveAt, asked ? 2 : 1);
    if (!explain) {
      console.error('gate: --reprove-from goes with --explain');
      process.exit(2);
    }
    const git = (...a) => spawnSync('git', a, { encoding: 'utf8' });
    const found = gatedHead({
      passed: passedGates(resolve('out/runs/gate')),
      from: asked,
      full: (ref) => {
        const done = git('rev-parse', '--verify', '--quiet', `${ref}^{commit}`);
        return done.status === 0 ? done.stdout.trim() : null;
      },
      isAncestor: (sha) => git('merge-base', '--is-ancestor', sha, 'HEAD').status === 0,
    });
    if (found.error) {
      console.error(found.error);
      process.exit(2);
    }
    reproveFrom = found.commit;
    console.log(`gate: re-proving from the passed device gate at ${reproveFrom.slice(0, 12)}`);
  }
  installShutdown();
  // A tier run prints its results only (not under CI or DIGI_NX_TICKS): the narration goes to the details file.
  const quiet = Boolean(tier) && !explain && !process.env.CI && !process.env.DIGI_NX_TICKS;
  const details = quiet
    ? `out/runs/gate-log/${new Date().toISOString().replace(/[:.]/g, '-')}-${process.pid}.txt`
    : undefined;
  const narration = details ? detailsWriter(resolve(details)) : console.log;
  const divert = (line) =>
    Boolean(details) && NARRATION.test(line.replace(/^\[(host|device)\] /, '')) && (narration(line), true);
  const note = (line) => divert(line) || console.log(line);
  const hostTally = newTally();
  const deviceTally = newTally();
  if (tier?.pgo) {
    try {
      const warnings = pgoReport(pgoRead, process.env, note);
      if (warnings.length) {
        process.on('exit', () => {
          console.log('gate: PGO status again, from the start of the gate:');
          for (const line of warnings) console.log(line);
        });
      }
    } catch {
      /* The PGO status is advice and never fails the gate. */
    }
  }
  // Registered after the PGO warnings, so these are the last lines however the gate ends.
  if (details)
    process.on('exit', (code) => {
      for (const line of closingLines(code, [hostTally, deviceTally], details)) console.log(line);
    });
  // Nx prints the quiet `summary` style when it detects an AI agent, so nothing appears until the end.
  // `static-failures-only` prints one line per finished task as it finishes (a tick, `nx run project:target`
  // and the cache status) and the full output of failed tasks. A person can still choose another style
  // with NX_DEFAULT_OUTPUT_STYLE or `--output-style`.
  const styled = (command) =>
    tier && !explain && !process.env.NX_DEFAULT_OUTPUT_STYLE && !args.some((arg) => arg.startsWith('--output-style'))
      ? [...command, '--output-style=static-failures-only']
      : command;
  // A CI runner has no shared cache server: the gate neither starts nor asks one (DIGI_NX_REMOTE=0 does the same by hand).
  const noRemote = Boolean(process.env.CI) || process.env.DIGI_NX_REMOTE === '0';
  if (noRemote) process.env.DIGI_NX_REMOTE = '0';
  const wrap = (command) =>
    tier && !explain && !noRemote
      ? ['node', ['tools/nx/remote-cache.mjs', 'exec', '--access', tier.access, '--', 'pnpm', 'nx:pilot', ...command]]
      : ['pnpm', ['nx:pilot', ...command]];
  const specs = [
    tierCommand ? { ...tierCommand, flags: [...tierCommand.flags] } : { verb: 'affected', flags: [...args] },
  ];
  if (tier?.skipCache) specs[0].flags.push(...fullTierFlags(tier).flags);
  // A CI runner has no generated SHARC core and no desktop GUI libraries: the crates tagged `rust-local` (tools/nx/cargo.mjs) are not linted there.
  if (process.env.CI && tier?.targets?.includes('rust-clippy')) specs[0].flags.push('--exclude', 'tag:rust-local');
  if (tier?.env) Object.assign(process.env, tier.env);
  // The full gate (`test:all`) records guest coverage in every device test it runs: the per-test map below (docs/TESTING.md "Coverage map").
  if (tierName === 'all' && !explain) process.env.DIGI_GATE_COVERAGE ??= '1';
  if (tier?.cachedRustTests) {
    // Affected against the gate base, limited to the cached crates by excluding the others (`--projects` would reach cargo through `affected`).
    specs.push({
      verb: 'affected',
      diff: baseArgs(),
      targets: ['rust-tests'],
      flags: ['--exclude', '!tag:rust-cached'],
    });
  }
  if (shard && (!tier || tier.runMany || tier.ownedDevice)) {
    console.error('gate: --shard goes with a level that has no device selection (test, changed, integration)');
    process.exit(2);
  }
  if (shard) {
    // The durations to balance by: only the file asked for. Every shard must read the same inputs or the shards would not partition the
    // tasks, so nothing is picked up by itself (a gate run that ends between two shards would change the split); without one it hashes.
    let seconds;
    if (durationsFile) {
      try {
        seconds = readDurations(durationsFile);
      } catch (error) {
        // Every shard must split the same way: a file that one shard cannot read must not make that shard split alone.
        console.error(`gate: durations ${durationsFile} not read (${error.message})`);
        process.exit(2);
      }
    }
    const sharded = [];
    for (const spec of specs) {
      const graphArgs = renderCommand(spec).filter((arg) => !asksExplain([arg]));
      const graph = spawnSync('node', ['tools/nx/nx.mjs', ...graphArgs, '--graph=stdout'], {
        encoding: 'utf8',
        maxBuffer: 1 << 28,
      });
      if (graph.status !== 0) {
        console.error(`gate: the task graph for the shard failed:\n${(graph.stderr || graph.stdout).slice(-2000)}`);
        process.exit(graph.status ?? 1);
      }
      const plan = planShard(parseGraph(graph.stdout), spec.targets, shard.index, shard.count, seconds);
      console.log(
        `gate: shard ${shard.index}/${shard.count} (${plan.how}): ${plan.tasks.length} of ${plan.selected} tasks of \`${spec.verb} -t ${spec.targets.length} targets\``,
      );
      if (explain) for (const task of plan.tasks) console.log(`gate: shard task ${task}`);
      const part = shardCommand(spec, plan.projects);
      if (part) sharded.push(part);
    }
    if (!sharded.length) console.log(`gate: shard ${shard.index}/${shard.count} has no tasks`);
    specs.splice(0, specs.length, ...(explain ? [] : sharded));
  }
  if (tier?.byFolder && !explain && !shard) {
    const { byFolder } = await import('./local-tests.mjs');
    specs.splice(0, specs.length, ...byFolder(specs, baseArgs()));
  }
  const commands = (explain ? explainOnly(specs) : specs).map(renderCommand);
  // The repo-wide checks (test-names, env-registry, fixed-waits ...) hang off `workspace:lint`, and `workspace` owns only the files
  // no project owns: a change inside projects never makes it affected. Every tier that lints runs it, so the gate covers CI's `mise run test`.
  // `nx run` has no --explain: the plan prints the line `gate: nx run workspace:lint` and test-plans.mjs reads it.
  if (tier && !tier.runMany && tier.targets?.includes('lint') && (!shard || shard.index === 1))
    if (explain) console.log(`gate: nx ${WORKSPACE_LINT.join(' ')} (always, whatever is affected)`);
    else commands.unshift(WORKSPACE_LINT); // first: it is the quickest and fails before the long tasks
  // The device tests the changed files select by ownership and the basic device check: test-subset.mjs plans the run (it runs it itself, with the
  // remote cache and the compact output); the plan alone with --explain. Each command has its own trace dir and summary.
  const ownedCommand = deviceByOwnership(tier, allAffected)
    ? [
        'node',
        [
          'tools/nx/test-subset.mjs',
          '--gate',
          '--base',
          process.env.DIGI_GATE_BASE,
          ...(wide ? ['--wide'] : []),
          ...(allDevices ? ['--all-devices'] : []),
          ...(reproveFrom ? ['--reprove-from', reproveFrom] : []),
          ...(details ? ['--details', resolve(details)] : []),
          '--level',
          tierName,
          ...(explain ? [] : ['--run']),
        ],
      ]
    : undefined;
  // The fan-out guard first: a change that selects too many device tests fails in seconds, before any Nx target runs.
  if (ownedCommand && !explain) {
    const guard = spawnSync(
      'node',
      [
        'tools/nx/test-subset.mjs',
        '--gate',
        '--base',
        process.env.DIGI_GATE_BASE,
        '--guard',
        ...(wide ? ['--wide'] : []),
        ...(allDevices ? ['--all-devices'] : []),
        ...(details ? ['--details', resolve(details)] : []),
      ],
      { stdio: 'inherit' },
    );
    if (guard.status !== 0) process.exit(guard.status ?? 1);
    process.env.DIGI_DEVICE_CHECKED = String(process.pid); // the guard checked the branch for the whole selection
  }
  // The committed objects at the start: a change during the run fails the gate (object-state.mjs).
  const objectsAtStart = tier && !explain ? objectState('.') : undefined;
  const objectsMoved = () => (objectsAtStart ? changedObjects(objectsAtStart, objectState('.')) : []);
  // The host commands run one after the other. The device command (guard and rig preflight first, inside it) runs at
  // the same time as that chain, so the emulators fill the machine while the host tasks wind down; the emulator slots
  // (emu-slot.mjs) admit one only when its cores fit the core budget, so the two never oversubscribe the machine. Both always run
  // to the end: a failure in one does not stop the other, and the exit status is the first failure found.
  // DIGI_GATE_SERIAL=1 runs them one after the other (the way before the overlap). In the overlap the device command's dependency closure
  // is built first, in one Nx run; the device run keeps it in its graph (restored from cache, so its keys match a plain run).
  const plan = ownedCommand ? overlapPlan(ownedCommand, process.env) : undefined;
  const concurrent = Boolean(ownedCommand) && !explain && !plan.serial;
  const results = [];
  const runCommand = async (command, { signal, host = false } = {}) => {
    const isArea = command === plan?.device || command === plan?.prebuild || command === ownedCommand;
    const [file, fileArgs] = isArea ? command : wrap(styled(command));
    const tag = concurrent ? (isArea && !host ? 'device' : 'host') : '';
    const say = (text) => note(tag ? `[${tag}] ${text}` : text);
    say(`gate: ${file} ${fileArgs.join(' ')}`);
    const startedAt = Date.now();
    // A tier run keeps its trace in out/runs/gate/<stamp>/: Nx's task profile and the emulator slot waits.
    // NX_PROFILE is joined to the cwd by Nx, so it is passed relative.
    let traceDir;
    const env = { ...process.env, DIGI_NX_TICKS: '1' };
    if (tier && !explain) {
      traceDir = resolve(
        'out/runs/gate',
        new Date(startedAt).toISOString().replace(/[:.]/g, '-') + (tag ? `-${tag}` : ''),
      );
      mkdirSync(traceDir, { recursive: true });
      env.NX_PROFILE = relative(process.cwd(), `${traceDir}/nx-profile.json`);
      env.DIGI_TRACE_DIR = traceDir;
      say(`gate: trace dir ${traceDir}`);
      // A run with no ownership selection (the full tier, or Nx affected over every device target) records only its scope; the report reads its device runs from Nx.
      if (!isArea && !deviceByOwnership(tier, allAffected) && tier.targets.some((t) => t.startsWith('test-device')))
        try {
          writeSelection(
            traceDir,
            wholeRecord({
              meta: runMeta(resolve('.'), { base: process.env.DIGI_GATE_BASE, level: tierName, wide, allDevices }),
              scope: tier.runMany ? 'all' : 'affected',
            }),
          );
        } catch (e) {
          say(`selection record not written: ${e.message}`);
        }
    }
    // Device-test runs record their reads under <trace dir>/reads; the comparison below reports the uncovered ones.
    const recording = traceDir ? readAuditRecording(traceDir, process.env) : undefined;
    if (recording) Object.assign(env, recording.env);
    if (signal?.aborted) {
      say('gate: not started: the gate was cancelled');
      return { status: 143, cancelled: true, tag };
    }
    const tally = isArea && !host ? deviceTally : hostTally;
    const onLine = (line) => tallyLine(tally, line);
    const hideTicks = !process.env.CI && !process.env.DIGI_NX_TICKS;
    const status = await spawnTagged(file, fileArgs, env, tag, { signal, onLine, hideTicks, divert });
    let auditFailed = false;
    if (recording && !signal?.aborted) {
      const mode = readAuditMode(process.env);
      const compare = readAuditComparison(recording, mode);
      if (compare) {
        say(`gate: read audit of the device-test reads (${mode === 'fail' ? 'failing' : 'report only'})`);
        // report only: neither a gap nor a crash of the comparison fails the gate or skips what follows
        const status = spawnSync('node', compare, { stdio: 'inherit' }).status;
        if (status !== 0 && mode !== 'fail') say(`gate: read audit exited ${status} (report only, ignored)`);
        auditFailed = mode === 'fail' && status !== 0;
        if (auditFailed)
          say(
            `gate: failed because of the read audit: reads the cache key does not cover (list: ${compare.find((a) => a.startsWith('--out='))?.slice(6)}; fix: docs/TESTING.md "Read audit")`,
          );
      }
    }
    const result = { status, auditFailed, startedAt, traceDir, tag, cancelled: Boolean(signal?.aborted) };
    results.push(result);
    return result;
  };
  const hostChain = () => runChain(commands, (command) => runCommand(command));
  let outcome;
  if (concurrent) {
    // A failed host task does not stop the device command (gate-overlap.mjs); only a failed prebuild keeps it from starting.
    const overlapped = await runWithPrebuild({
      prebuild: () => runCommand(plan.prebuild, { host: true }),
      host: hostChain,
      device: (signal) => runCommand(plan.device, { signal }),
    });
    if (overlapped.prebuildFailed)
      console.error('gate: building the device dependencies failed; the device part did not start');
    outcome = overlapOutcome({ ...overlapped, hostTally, deviceTally });
  } else {
    const done = await hostChain();
    const hostFailed = done.some((r) => r.status !== 0 || r.auditFailed);
    // --explain shows the overlapped plan: the prebuild of the shared dependencies, then the device command without them
    if (explain && plan && !plan.serial && !hostFailed) await runCommand(plan.prebuild);
    const device = ownedCommand ? await runCommand(explain && !plan.serial ? plan.device : ownedCommand) : undefined;
    outcome = overlapOutcome({ host: done, device, cancelled: false, hostTally, deviceTally });
  }
  // The summaries after the run. The Nx task history is per workspace: when the two chains overlap it holds both, so it prints once, from the first start.
  if (tier && !explain && results.length) {
    const first = Math.min(...results.map((r) => r.startedAt));
    // Nx records the run in its task history when the command ends; the durations come from there.
    try {
      narration(`gate: this run, from the Nx task history\n${report(readRuns(first))}`);
    } catch (error) {
      console.log(`gate: no task history (${error.message})`);
    }
    for (const r of results) {
      if (!r.traceDir) continue;
      for (const [summary, what] of [
        [traceSummary, 'trace summary'],
        [retrySummary, 'retry summary'],
      ]) {
        try {
          const text = (r.tag ? `[${r.tag}] ` : '') + summary(r.traceDir);
          narration(text);
          if (details && summary === retrySummary && !text.endsWith('retried (0)')) console.log(text);
        } catch (error) {
          console.log(`gate: no ${what} (${error.message})`);
        }
      }
    }
  }
  // Files of this run that had the real DSP and never used it: advice, never a failure.
  if (results.length && !explain) {
    try {
      const since = Math.min(...results.map((r) => r.startedAt));
      const mine = readTestFiles([resolve('.')], since).filter((r) => r.lane === basename(resolve('.')));
      for (const line of unusedDspLines(mine)) console.log(line);
    } catch (error) {
      console.log(`gate: no report of the unused real DSP (${error.message})`);
    }
  }
  // The coverage map of the device runs of this gate: a step after the run, never a failure of it.
  if (tierName === 'all' && !explain && process.env.DIGI_GATE_COVERAGE === '1' && results.length) {
    const map = spawnSync('node', ['tools/devtools/coverage_map.ts'], { stdio: 'inherit' });
    if (map.status !== 0) console.log(`gate: coverage map exited ${map.status} (not a gate failure)`);
  }
  const moved = objectsMoved();
  if (moved.length) console.error(objectChangeMessage(moved));
  else for (const line of outcome.lines) console.error(line);
  const code = moved.length ? 1 : (outcome.code ?? 0);
  // The one place a gate run ends: its record gets the exit status (a killed gate writes none, which reads as not passed).
  for (const r of results) {
    if (!r.traceDir) continue;
    try {
      writeOutcome(r.traceDir, {
        meta: runMeta(resolve('.'), { base: process.env.DIGI_GATE_BASE, level: tierName }),
        status: code,
      });
    } catch (e) {
      console.error(`gate: outcome record not written: ${e.message}`);
    }
  }
  if (code) process.exit(code);
}
