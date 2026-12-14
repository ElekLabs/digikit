// The trainer of a repository wired together: the PGO objects (pgo-workspace.mjs) plus the effects a training needs (processes, the clock, the
// output). `forHost` builds them for this machine. Nothing is touched when the object is built.
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { benchlockCommand } from '../../nx/bench-lock.mjs';
import { targetDir } from '../../nx/rust-env.mjs';
import { InstrumentedBuild } from './instrumented-build.mjs';
import { ProcessRunner } from './process-runner.mjs';
import { ProfilePublisher } from './profile-publisher.mjs';
import { TARGETS } from './training-targets.mjs';
import { TrainingInputs } from './training-inputs.mjs';
import { TrainingOrigin } from './training-origin.mjs';
import { TrainingPlan } from './training-plan.mjs';
import { Trainer } from './trainer.mjs';
import { WorkloadRunner } from './workload-runner.mjs';

export class TrainingWorkspace {
  #trainer;

  /**
   * @param {{ pgo: import('./pgo-workspace.mjs').PgoWorkspace, env: Record<string, string | undefined>, processes: ProcessRunner, log: (line: string) => void, pid: number,
   *   now: () => number, monotonic: () => number, afterTraining?: () => void, targetDir?: (gen: string, variant: string) => string }} options
   *   `now`: wall seconds, `monotonic`: seconds from any start
   */
  constructor({ pgo, env, processes, log, pid, now, monotonic, afterTraining, targetDir: dirOf = targetDir }) {
    const exec = (argv, options) => processes.run(argv, options);
    const run = (argv) => processes.run(argv);
    this.#trainer = new Trainer({
      toolchain: pgo.toolchain,
      cores: pgo.cores,
      keys: pgo.keys,
      store: pgo.store,
      plans: new TrainingPlan({ run }),
      inputs: new TrainingInputs({ digests: pgo.digests, root: pgo.root }),
      build: new InstrumentedBuild({
        root: pgo.root, targets: TARGETS, toolchain: pgo.toolchain, files: pgo.files, exec, targetDir: dirOf, env,
      }), // prettier-ignore
      runner: new WorkloadRunner({ files: pgo.files, exec, env }),
      publisher: new ProfilePublisher({ store: pgo.store, files: pgo.files, toolchain: pgo.toolchain, exec: run, now }),
      origin: new TrainingOrigin({ run: pgo.run }),
      files: pgo.files,
      stateDir: (device) => join(pgo.root, 'out', 'native', 'pgo', device, pgo.toolchain.triple),
      pid,
      now,
      monotonic,
      log,
      afterTraining,
    });
  }

  get trainer() {
    return this.#trainer;
  }

  /** The training workspace of this machine. After a training, the old experiment output of the state directories is cleaned (native_pgo.py clean). */
  static forHost({ pgo, env = process.env, log = console.log } = {}) {
    const processes = new ProcessRunner({ root: pgo.root, env, spawn: spawnSync, lock: benchlockCommand });
    return new TrainingWorkspace({
      pgo,
      env,
      processes,
      log,
      pid: process.pid,
      now: () => Date.now() / 1000,
      monotonic: () => performance.now() / 1000,
      afterTraining: () => processes.run(['uv', 'run', 'python', '-m', 'tools.emulator.native_pgo', 'clean']),
    });
  }
}
