// `wb pgo`: the PGO profile of the emulator builds. The key, the store of trained profiles, the policy that picks a profile for a build and the
// reports are in tools/devtools/pgo/ (one concern per file); this file parses the arguments, calls the report and prints it.
//
//     wb pgo check   [--device dn2|dt2|both|all]            ok / stale / missing of this tree's key; exit 0 only when every device is ok
//     wb pgo status  [--device ...] [--format json]         per device: the state, the profile in use and when it was trained
//     wb pgo resolve --device D [--gen DIR] [--gen2 DIR] [--daemon] [--launch] [--format json|flags]
//                                                          the decision for a build: {state, detail, profile, flags, warning, error, info};
//                                                          --gen: a test build of that core (no RUSTFLAGS and core checks);
//                                                          --launch: the workbench dev launch, which never blocks: no profile, no core or a key
//                                                          that cannot be computed give one warning and a plain build;
//                                                          --format flags prints only the RUSTFLAGS text (empty: build plain), warnings and errors on stderr
//     wb pgo cores   --device D                             {gen, gen2}: the generated core(s) a profile of D is keyed with (gen2: `both` only)
//     wb pgo key     --device D [--gen DIR] [--gen2 DIR]    {key, components, files, packages, desktop}: what a training records
//     wb pgo record  --device D [--key K]                   {record, profile}: the record of K, else the newest record
//     wb pgo flags   PROFILE [--stand-in]                   the RUSTFLAGS text of a profile-use build (--stand-in: PROFILE is not a file)
//     wb pgo link-current --device D                        point <store>/<D>/<triple>/current.profdata at the newest stored profile
//     wb pgo build   --target daemon --device D [--path]    build the profile-guided digi-emud of the patchkit proofs and print its path (--path: print the
//                                                          path only, built or not); resolve --daemon decides with the daemon's core
//     wb pgo train   --device dn2|dt2|both|all [--force] [--runs N] [--fixture-dn2 DIR] [--fixture-dt2 DIR]
//                                                          train the profile of each device (about 45 to 60 minutes cold for `all`): instrumented build, workload
//                                                          (tests/scenarios/pgo-train.json), merge, publish into the store. A training whose key is current is
//                                                          skipped; --force trains again. `both` needs the runtime fixtures of both devices (`mise run perf:fixture`).
//
// Policy of `resolve` (pgo/profile-resolver.mjs): key match -> ok; drifted key -> the newest stored profile with one warning; no profile -> error
// naming `mise run perf:pgo` and DIGI_EMU_PGO=0; DIGI_EMU_PGO=0, a host that is not macOS arm64 and a target without a profile (Syntakt) -> off (plain).
import { resolve as resolvePath } from 'node:path';
import { fileURLToPath } from 'node:url';
import { PgoReport } from './pgo/pgo-report.mjs';
import { PgoWorkspace } from './pgo/pgo-workspace.mjs';
import { TARGETS } from './pgo/training-targets.mjs';
import { TrainingWorkspace } from './pgo/training-workspace.mjs';

export const pgoUsage = `wb pgo check [--device dn2|dt2|both|all] | status [--device D] [--format json] | resolve --device D [--gen DIR] [--gen2 DIR] [--daemon] [--launch] [--format json|flags]
       | cores --device D | key --device D [--gen DIR] [--gen2 DIR] | record --device D [--key K] | flags PROFILE [--stand-in] | link-current --device D
       | build --target daemon --device D [--path]
       | train --device dn2|dt2|both|all [--force] [--runs N] [--fixture-dn2 DIR] [--fixture-dt2 DIR]`;

const VALUE = new Set(['device', 'gen', 'gen2', 'format', 'key', 'runs', 'target', 'fixture-dn2', 'fixture-dt2']);
const SWITCH = {
  '--stand-in': 'standIn',
  '--launch': 'launch',
  '--force': 'force',
  '--daemon': 'daemon',
  '--path': 'path',
};
const DEVICES = Object.keys(TARGETS);

const parse = (args) => {
  const opts = {};
  const words = [];
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (a.startsWith('--') && VALUE.has(a.slice(2))) {
      if (i + 1 >= args.length) throw new Error(`${a} needs a value`);
      opts[a.slice(2)] = args[++i];
    } else if (SWITCH[a]) opts[SWITCH[a]] = true;
    else if (a.startsWith('--')) throw new Error(`unknown option ${a}\n${pgoUsage}`);
    else words.push(a);
  }
  if (opts.format && !['json', 'text', 'flags'].includes(opts.format))
    throw new Error('--format is json, text or flags');
  return { opts, words };
};

const devices = ({ device = 'all' }) => {
  if (device === 'all') return DEVICES;
  if (!DEVICES.includes(device)) throw new Error(`--device is ${DEVICES.join(', ')} or all (got ${device})`);
  return [device];
};
const trainTargets = ({ device }) => {
  if (device === undefined) throw new Error(`train needs --device ${DEVICES.join(', ')} or all`);
  return devices({ device });
};
const target = ({ device }) => {
  if (!DEVICES.includes(device)) throw new Error(`--device is ${DEVICES.join(', ')}`);
  return device;
};
const cores = (opts) => ({ gen: opts.gen && resolvePath(opts.gen), gen2: opts.gen2 && resolvePath(opts.gen2) });

/**
 * Run one `wb pgo` command.
 * @param {string[]} args the words after `pgo`
 * @param {{ env?: Record<string, string | undefined>, out?: Pick<Console, 'log' | 'error'>, workspace?: () => PgoWorkspace,
 *   trainer?: (pgo: PgoWorkspace) => import('./pgo/trainer.mjs').Trainer,
 *   daemon?: (pgo: PgoWorkspace) => import('./pgo/daemon-build.mjs').DaemonBuild }} [io]  `workspace`: builds the objects once the arguments parse; `trainer`, `daemon`: build the trainer and the daemon build
 * @returns {number} the exit status
 */
export const pgoMain = (
  args,
  {
    env = process.env,
    out = console,
    workspace: build = () => PgoWorkspace.forHost({ env }),
    trainer: buildTrainer = (pgo) => TrainingWorkspace.forHost({ pgo, env, log: (line) => out.log(line) }).trainer,
    daemon: buildDaemon = (pgo) => TrainingWorkspace.forHost({ pgo, env, log: (line) => out.error(line) }).daemon,
  } = {},
) => {
  let built;
  const workspace = () => (built ??= build());
  const [sub, ...rest] = args;
  const { opts, words } = parse(rest);
  const json = opts.format === 'json';
  const runs = {
    check: () => workspace().report.check(devices(opts), { cores: cores(opts), json }),
    status: () => workspace().report.status(devices(opts), { json }),
    resolve: () =>
      workspace().report.resolve(target(opts), {
        cores: opts.daemon ? { gen: workspace().daemonCore(target(opts)) } : cores(opts),
        format: opts.format,
        launch: opts.launch,
      }),
    cores: () => workspace().report.cores(target(opts)),
    key: () => workspace().report.key(target(opts), { cores: cores(opts) }),
    record: () => workspace().report.record(target(opts), opts.key),
    flags: () => {
      if (words.length !== 1) throw new Error('flags PROFILE');
      return workspace().report.flags(words[0], { standIn: opts.standIn });
    },
    'link-current': () => workspace().report.linkCurrent(target(opts)),
    build: () => {
      if (opts.target !== 'daemon') throw new Error('build needs --target daemon');
      const daemon = buildDaemon(workspace());
      // `--path` of a device with no PGO target answers nothing: no daemon of that kind, not an error
      if (opts.path)
        return { out: DEVICES.includes(opts.device) ? [daemon.binaryPath(opts.device)] : [], err: [], status: 0 };
      return { out: [daemon.build(target(opts))], err: [], status: 0 };
    },
    train: () => {
      const targets = trainTargets(opts);
      const trainer = buildTrainer(workspace());
      const runs = opts.runs === undefined ? 1 : Number(opts.runs);
      if (!Number.isInteger(runs) || runs < 1) throw new Error('--runs is a positive integer');
      const fixtures = { dn2: opts['fixture-dn2'], dt2: opts['fixture-dt2'] };
      for (const device of targets) trainer.train(device, { force: opts.force, runs, fixtures });
      return { out: [], err: [], status: 0 };
    },
  };
  if (!runs[sub]) throw new Error(`usage: ${pgoUsage}`);
  let done;
  try {
    done = runs[sub]();
  } catch (error) {
    // the workbench launch never blocks: whatever fails becomes one warning and a plain build
    if (!(sub === 'resolve' && opts.launch)) throw error;
    done = PgoReport.launchFailed(error, { format: opts.format });
  }
  for (const line of done.err) out.error(line);
  for (const line of done.out) out.log(line);
  return done.status;
};

if (process.argv[1] && resolvePath(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = pgoMain(process.argv.slice(2));
  } catch (error) {
    console.error(`wb pgo: ${error.message}`);
    process.exitCode = 1;
  }
}
