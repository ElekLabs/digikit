// Trains the PGO profile of a target: build instrumented, run the workload, merge, publish under its content name and record it by key.
//   key -> (skip when the stored training is current) -> host build -> core libraries -> runs -> merge and publish -> record
// This class orders the steps and decides; every effect (builds, processes, files, git, the clock) is in a collaborator given to the constructor,
// and nothing happens before `train` is called. Layout of the store: profile-store.mjs; the key: profile-key.mjs.
import { join } from 'node:path';
import { PhaseClock } from './phase-clock.mjs';
import { isCurrentTraining } from './training-inputs.mjs';
import { trainingRecord } from './training-record.mjs';

export class Trainer {
  #collaborators;

  /**
   * @param {{ toolchain: import('./toolchain.mjs').Toolchain, cores: import('./generated-cores.mjs').GeneratedCores, keys: import('./profile-key.mjs').ProfileKey,
   *   store: import('./profile-store.mjs').ProfileStore, plans: import('./training-plan.mjs').TrainingPlan, inputs: import('./training-inputs.mjs').TrainingInputs,
   *   build: import('./instrumented-build.mjs').InstrumentedBuild, runner: import('./workload-runner.mjs').WorkloadRunner,
   *   publisher: import('./profile-publisher.mjs').ProfilePublisher, origin: import('./training-origin.mjs').TrainingOrigin,
   *   files: import('./node-file-system.mjs').NodeFileSystem, stateDir: (device: string) => string, pid: number, now: () => number, monotonic: () => number,
   *   log: (line: string) => void, output: import('./experiment-output.mjs').ExperimentOutput }} collaborators
   *   `stateDir`: logs and raw profiles of a device's trainings; `output`: clears the old experiment output of it
   */
  constructor(collaborators) {
    this.#collaborators = collaborators;
  }

  /**
   * Train one target.
   * @param {string} device dn2, dt2 or both
   * @param {{ force?: boolean, runs?: number, fixtures?: { dn2?: string, dt2?: string } }} [options]
   * @returns {{ trained: boolean, key: string }} `trained` is false when the stored training was current
   */
  train(device, { force = false, runs = 1, fixtures } = {}) {
    const c = this.#collaborators;
    this.#preflight();
    const phases = new PhaseClock({ now: c.monotonic, report: c.log }).begin();
    const cores = c.cores.select(device);
    const plan = c.plans.load(device, cores, fixtures);
    const info = c.keys.compute(device, cores);
    const desktop = device === 'dn2' ? c.keys.desktopDigest() : undefined;
    const inputs = c.inputs.digest(plan, runs);
    phases.done('key');
    const stored = c.store.findByKey(device, info.key);
    if (
      !force &&
      isCurrentTraining(stored, {
        profileExists: Boolean(stored?.profdata) && c.files.isFile(c.store.profilePath(device, stored)),
        inputs,
        desktop,
        fixtures: plan.fixtures,
      })
    ) {
      c.log(`${device} profile ${info.key.slice(0, 16)} is current: training skipped (--force trains again)`);
      return { trained: false, key: info.key };
    }
    const state = c.stateDir(device);
    const binary = c.build.host(device, join(state, 'instrument-build.log'));
    phases.done('host-build');
    const libraries = {};
    for (const [libDevice, gen] of this.#libraryCores(device, cores)) {
      libraries[libDevice] = c.build.library(libDevice, gen, join(state, `instrument-lib-${libDevice}.log`));
      phases.done(`library-${libDevice}`);
    }
    const rawDir = join(state, `raw-${c.pid}`);
    let profile;
    const seconds = [];
    const gates = [];
    try {
      c.files.resetDir(rawDir);
      for (let number = 1; number <= runs; number++) {
        const outDir = plan.kind === 'app' ? state : join(state, `train-${number}`);
        const done = c.runner.run(plan, { binary, libraries, rawDir, number, outDir });
        seconds.push(done.seconds);
        if (done.line) gates.push(done.line);
        c.log(`train run ${number}: ${done.seconds.toFixed(1)} s`);
      }
      phases.done('runs');
      profile = c.publisher.publish(device, rawDir);
    } finally {
      c.files.removeTree(rawDir); // a failed run leaves no raw profiles
      c.output.clean(state);
    }
    phases.done('merge');
    const record = trainingRecord({
      key: info,
      plan,
      inputs,
      desktop,
      cores,
      rustc: c.toolchain.rustcVersion(),
      sysroot: c.toolchain.directory(),
      triple: c.toolchain.triple,
      features: c.keys.features(device),
      profile: { path: profile.path, sha256: profile.sha256, size: profile.size },
      rawFlag: c.build.rawFlag(device),
      runs,
      libraries: Object.keys(libraries),
      merge: profile.merge,
      seconds,
      gates,
      phases: phases.seconds,
      created: new Date(c.now() * 1000).toISOString(),
      origin: c.origin.describe(),
      trainedAt: c.now(),
    });
    const evicted = c.publisher.record(device, record);
    if (evicted.length) c.log(`profile store: evicted ${evicted.length} old keys`);
    c.log(`trained ${profile.path} (${profile.size} bytes) key ${info.key.slice(0, 16)} in ${phases.total()} s`);
    return { trained: true, key: info.key };
  }

  #preflight() {
    const { toolchain } = this.#collaborators;
    if (!toolchain.supportsPgo) throw new Error('native PGO is only set up for aarch64 macOS');
    if (!toolchain.installed())
      throw new Error(`missing rustup toolchain ${toolchain.directory()} (rustup toolchain install ${toolchain.name})`);
  }

  /** @returns {[string, string][]} the device and generated core of each library a training of `device` runs instrumented */
  #libraryCores(device, { gen, gen2 }) {
    if (device === 'both') return [['dn2', gen], ['dt2', gen2]]; // prettier-ignore
    return [[device, gen]];
  }
}
