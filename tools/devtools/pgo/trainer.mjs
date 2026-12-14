// Trains the PGO profile of a target: build instrumented, run the workload, merge, publish under its content name and record it by key.
//   preflight -> key -> (skip when the stored training is current) -> host build -> core libraries -> runs -> merge and publish -> record
// This class orders the steps and decides; every effect (builds, processes, files, git, the clock) is in a collaborator given to the constructor,
// and nothing happens before `train` is called. Layout of the store: profile-store.mjs; the key: profile-key.mjs.
import { join } from 'node:path';
import { PhaseClock } from './phase-clock.mjs';
import { isCurrentTraining } from './training-inputs.mjs';
import { trainingRecord } from './training-record.mjs';
import { targetOf } from './training-targets.mjs';

export class Trainer {
  #inputs;
  #builds;
  #runner;
  #published;
  #host;

  /**
   * The collaborators come in five groups.
   * @param {{
   *   inputs: { preflight: import('./training-preflight.mjs').TrainingPreflight, keys: import('./profile-key.mjs').ProfileKey,
   *     digests: import('./training-inputs.mjs').TrainingInputs, toolchain: import('./toolchain.mjs').Toolchain },
   *   builds: import('./instrumented-build.mjs').InstrumentedBuild,
   *   runner: import('./workload-runner.mjs').WorkloadRunner,
   *   published: { store: import('./profile-store.mjs').ProfileStore, publisher: import('./profile-publisher.mjs').ProfilePublisher,
   *     origin: import('./training-origin.mjs').TrainingOrigin },
   *   host: { files: import('./node-file-system.mjs').NodeFileSystem, output: import('./experiment-output.mjs').ExperimentOutput,
   *     stateDir: (device: string) => string, pid: number, now: () => number, monotonic: () => number, log: (line: string) => void }
   * }} collaborators
   *   `inputs`: what the key and the record read; `published`: where the profile goes; `host`: files, clock, output (`stateDir`: logs and raw profiles
   *   of a device's trainings; `output`: clears the old experiment output of it; `now`: wall seconds, `monotonic`: seconds from any start)
   */
  constructor({ inputs, builds, runner, published, host }) {
    this.#inputs = inputs;
    this.#builds = builds;
    this.#runner = runner;
    this.#published = published;
    this.#host = host;
  }

  /**
   * Train one target.
   * @param {string} device dn2, dt2 or both
   * @param {{ force?: boolean, runs?: number, fixtures?: { dn2?: string, dt2?: string } }} [options]
   * @returns {Promise<{ trained: boolean, key: string }>} `trained` is false when the stored training was current
   * @throws {Error} `cannot train <device>: ...` before any build, when an input is missing
   */
  async train(device, { force = false, runs = 1, fixtures } = {}) {
    const { preflight, keys, digests, toolchain } = this.#inputs;
    const { store, publisher, origin } = this.#published;
    const { files, output, log } = this.#host;
    const builds = this.#builds;
    const phases = new PhaseClock({ now: this.#host.monotonic, report: log }).begin();
    const { cores, plan } = preflight.check(device, fixtures);
    const info = keys.compute(device, cores);
    const desktop = targetOf(device).trainsOn === 'desktop' ? keys.desktopDigest() : undefined;
    const inputs = digests.digest(plan, runs);
    phases.done('key');
    const stored = store.findByKey(device, info.key);
    if (
      !force &&
      isCurrentTraining(stored, {
        profileExists: Boolean(stored?.profdata) && files.isFile(store.profilePath(device, stored)),
        inputs,
        desktop,
        fixtures: plan.fixtures,
      })
    ) {
      log(`${device} profile ${info.key.slice(0, 16)} is current: training skipped (--force trains again)`);
      return { trained: false, key: info.key };
    }
    const state = this.#host.stateDir(device);
    const binary = await builds.host(device, join(state, 'instrument-build.log'));
    phases.done('host-build');
    const libraries = {};
    for (const [libDevice, gen] of this.#libraryCores(device, cores)) {
      libraries[libDevice] = await builds.library(libDevice, gen, join(state, `instrument-lib-${libDevice}.log`));
      phases.done(`library-${libDevice}`);
    }
    const rawDir = join(state, `raw-${this.#host.pid}`);
    let profile;
    const seconds = [];
    const gates = [];
    try {
      files.resetDir(rawDir);
      for (let number = 1; number <= runs; number++) {
        const outDir = plan.kind === 'app' ? state : join(state, `train-${number}`);
        const done = await this.#runner.run(plan, { binary, libraries, rawDir, number, outDir });
        seconds.push(done.seconds);
        if (done.line) gates.push(done.line);
        log(`train run ${number}: ${done.seconds.toFixed(1)} s`);
      }
      phases.done('runs');
      profile = publisher.publish(device, rawDir);
    } finally {
      files.removeTree(rawDir); // a failed run leaves no raw profiles
      output.clean(state);
    }
    phases.done('merge');
    const now = this.#host.now;
    const record = trainingRecord({
      key: info,
      plan,
      inputs,
      desktop,
      cores,
      rustc: toolchain.rustcVersion(),
      sysroot: toolchain.directory(),
      triple: toolchain.triple,
      features: keys.features(device),
      profile: { path: profile.path, sha256: profile.sha256, size: profile.size },
      rawFlag: builds.rawFlag(device),
      runs,
      libraries: Object.keys(libraries),
      merge: profile.merge,
      seconds,
      gates,
      phases: phases.seconds,
      created: new Date(now() * 1000).toISOString(),
      origin: origin.describe(),
      trainedAt: now(),
    });
    const evicted = publisher.record(device, record);
    if (evicted.length) log(`profile store: evicted ${evicted.length} old keys`);
    log(`trained ${profile.path} (${profile.size} bytes) key ${info.key.slice(0, 16)} in ${phases.total()} s`);
    return { trained: true, key: info.key };
  }

  /** @returns {[string, string][]} the device and generated core of each library a training of `device` runs instrumented */
  #libraryCores(device, { gen, gen2 }) {
    return targetOf(device).cores.map((core, i) => [core, i === 0 ? gen : gen2]);
  }
}
