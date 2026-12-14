// The trainer, the daemon build and the experiment cleanup of a repository wired together: the PGO objects (pgo-workspace.mjs) plus the effects a training
// needs (processes, the clock, the progress sink). `forHost` builds them for this machine. Nothing is touched when the object is built.
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { benchlockCommand } from '../../nx/bench-lock.mjs';
import { targetDir } from '../../nx/rust-env.mjs';
import { DaemonBuild } from './daemon-build.mjs';
import { ExperimentOutput } from './experiment-output.mjs';
import { InstrumentedBuild } from './instrumented-build.mjs';
import { ProcessRunner } from './process-runner.mjs';
import { ProfilePublisher } from './profile-publisher.mjs';
import { TARGETS } from './training-targets.mjs';
import { TrainingInputs } from './training-inputs.mjs';
import { TrainingOrigin } from './training-origin.mjs';
import { TrainingPlan } from './training-plan.mjs';
import { TrainingPreflight } from './training-preflight.mjs';
import { Trainer } from './trainer.mjs';
import { WorkloadRunner } from './workload-runner.mjs';

export class TrainingWorkspace {
  #trainer;
  #daemon;
  #output;

  /**
   * @param {{ pgo: import('./pgo-workspace.mjs').PgoWorkspace, seams: ReturnType<typeof import('./host-seams.mjs').hostSeams>, env: Record<string, string | undefined>,
   *   processes: ProcessRunner, log: (line: string) => void, pid: number, now: () => number, monotonic: () => number,
   *   targetDir?: (gen: string, variant: string) => string }} options
   *   `seams`: the effects the PGO objects were built with; `now`: wall seconds, `monotonic`: seconds from any start
   */
  constructor({ pgo, seams, env, processes, log, pid, now, monotonic, targetDir: dirOf = targetDir }) {
    const { root, files, digests, run: git } = seams;
    const stream = (argv, options) => processes.stream(argv, options);
    const run = (argv) => processes.run(argv);
    const stateDir = (device) => join(root, 'out', 'native', 'pgo', device, pgo.toolchain.triple);
    this.#output = new ExperimentOutput({ files, now, stateDirs: () => Object.keys(TARGETS).map(stateDir) });
    this.#daemon = new DaemonBuild({
      resolver: pgo.resolver,
      daemonCore: (device) => pgo.daemonCore(device),
      toolchain: pgo.toolchain,
      files,
      stream,
      targetDir: dirOf,
      env,
    });
    this.#trainer = new Trainer({
      inputs: {
        preflight: new TrainingPreflight({
          toolchain: pgo.toolchain, cores: pgo.cores, plans: new TrainingPlan({ run }), files, root,
        }), // prettier-ignore
        keys: pgo.keys,
        digests: new TrainingInputs({ digests, root }),
        toolchain: pgo.toolchain,
      },
      builds: new InstrumentedBuild({
        targets: TARGETS, toolchain: pgo.toolchain, files, stream, targetDir: dirOf, env,
      }), // prettier-ignore
      runner: new WorkloadRunner({ files, stream, env }),
      published: {
        store: pgo.store,
        publisher: new ProfilePublisher({ store: pgo.store, files, toolchain: pgo.toolchain, exec: run, now }),
        origin: new TrainingOrigin({
          git: (argv) => git(['git', ...argv]),
          ancestry: (commit) => pgo.ancestry(commit),
        }),
      },
      host: { files, output: this.#output, stateDir, pid, now, monotonic, log },
    });
  }

  get trainer() {
    return this.#trainer;
  }

  /** @returns {DaemonBuild} the profile-guided daemon of the patchkit proofs */
  get daemon() {
    return this.#daemon;
  }

  /** @returns {ExperimentOutput} the old experiment output of every state directory */
  get output() {
    return this.#output;
  }

  /** The training workspace of this machine; the output of its long commands goes to `log`. */
  static forHost({ pgo, seams, env = process.env, log = console.log } = {}) {
    const processes = new ProcessRunner({
      root: seams.root,
      env,
      spawn: spawnSync,
      start: spawn,
      lock: benchlockCommand,
      progress: log,
    });
    return new TrainingWorkspace({
      pgo,
      seams,
      env,
      processes,
      log,
      pid: process.pid,
      now: () => Date.now() / 1000,
      monotonic: () => performance.now() / 1000,
    });
  }
}
