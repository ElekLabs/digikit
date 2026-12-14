// What a training needs before its first build: the toolchain, the generated cores, the private ready inputs, the replay fixtures and the desktop UI.
// One check, run first, so a training that cannot run fails at once with one message that names what is missing and how to get it (the workload plan
// of tools/emulator/pgo_workload.py holds the ready-input, fixture and stale-core checks; its message is passed on). It builds and runs nothing.
import { join } from 'node:path';
import { targetOf } from './training-targets.mjs';

const DESKTOP_DIST = 'apps/desktop/ui/dist/index.html';

export class TrainingPreflight {
  #toolchain;
  #cores;
  #plans;
  #files;
  #root;

  /**
   * @param {{ toolchain: import('./toolchain.mjs').Toolchain, cores: import('./generated-cores.mjs').GeneratedCores, plans: import('./training-plan.mjs').TrainingPlan,
   *   files: Pick<import('./node-file-system.mjs').NodeFileSystem, 'isFile'>, root: string }} options
   */
  constructor({ toolchain, cores, plans, files, root }) {
    this.#toolchain = toolchain;
    this.#cores = cores;
    this.#plans = plans;
    this.#files = files;
    this.#root = root;
  }

  /**
   * @param {string} device dn2, dt2 or both
   * @param {{ dn2?: string, dt2?: string }} [fixtures] directories of the replay fixtures of `both`
   * @returns {{ cores: { gen: string, gen2?: string }, plan: any }} the cores and the workload plan the training goes on with
   * @throws {Error} `cannot train <device>: <what is missing and how to get it>`
   */
  check(device, fixtures) {
    try {
      if (!this.#toolchain.supportsPgo) throw new Error('native PGO is only set up for aarch64 macOS');
      if (!this.#toolchain.installed())
        throw new Error(
          `missing rustup toolchain ${this.#toolchain.directory()} (rustup toolchain install ${this.#toolchain.name})`,
        );
      if (targetOf(device).needsDesktopDist && !this.#files.isFile(join(this.#root, DESKTOP_DIST)))
        throw new Error('apps/desktop/ui/dist is missing: run `mise run workbench:inputs`');
      const cores = this.#cores.select(device);
      return { cores, plan: this.#plans.load(device, cores, fixtures) };
    } catch (error) {
      throw new Error(`cannot train ${device}: ${error.message}`, { cause: error });
    }
  }
}
