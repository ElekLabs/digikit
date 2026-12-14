// The key of a PGO profile: which inputs a trained profile belongs to. The key is a sha256 over the components below; two trees with the same key
// can share a profile. The fast-region lists are read at run time and are not part of it.
//   sources         the local crates of the binary the profile is trained on and used by (content, not `gen/` below a crate)
//   locked          the lock entries of every crate of that binary's graph
//   generated       the generated SHARC core (`both`: generated2 too, and the device order)
//   rustc, triple, features, workload, flags_template
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { pythonJson, sha256Text } from './python-json.mjs';
import { APP_WORKLOAD, targetOf } from './training-targets.mjs';

export const FLAGS_TEMPLATE = '-Cprofile-use={profdata}';
const BOTH_WORKLOAD = 'both-v1';
// Top-level entries of the desktop crate that are no compiled code: `gen/` is rewritten by every tauri build, `icons/` and `project.json` are no code.
const DESKTOP_NON_CODE = new Set(['gen', 'icons', 'project.json']);

/** @returns {string} the key of a set of components */
export const keyOf = (components) => sha256Text(pythonJson(components, { sortKeys: true }));

/** @returns {string[]} the names of the components of `now` that `recorded` lacks or holds with another value */
export const changedComponents = (now, recorded) =>
  Object.entries(now)
    .filter(([name, value]) => recorded?.[name] !== value)
    .map(([name]) => name);

/** @returns {string} the workload name the profile of DT2 is keyed with: its scenario files and scenarios */
export const dt2WorkloadName = (workload) =>
  'coupled-run-dt2:' + workload.map(([file, names]) => `${file}=${names.join('+')}`).join(',');

export class ProfileKey {
  #root;
  #targets;
  #graphs;
  #digests;
  #toolchain;
  #workloads;
  #resetFixture;
  #desktopDir;
  #cores;

  /**
   * @param {{ root: string, targets: Record<string, { manifest: string, features: string }>,
   *   graphs: { load(device: string, binary: { manifest: string, features: string }): { packages: string[], locked: string } },
   *   digests: import('./tree-digest.mjs').TreeDigest, toolchain: import('./toolchain.mjs').Toolchain,
   *   workloads: () => { dt2: [string, string[]][] }, resetFixture: () => boolean, desktopDir: string, cores: import('./generated-cores.mjs').GeneratedCores }} options
   *   `targets`: the binary of each training target; `resetFixture`: whether a DN2 reset-state fixture is trained with `both`; `desktopDir`: the desktop crate
   */
  constructor({ root, targets, graphs, digests, toolchain, workloads, resetFixture, desktopDir, cores }) {
    this.#root = root;
    this.#targets = targets;
    this.#graphs = graphs;
    this.#digests = digests;
    this.#toolchain = toolchain;
    this.#workloads = workloads;
    this.#resetFixture = resetFixture;
    this.#desktopDir = desktopDir;
    this.#cores = cores;
  }

  /** @returns {string} the cargo features of the binary a profile of `device` is trained on and used by */
  features(device) {
    return this.#targets[device].features;
  }

  /** @returns {boolean} whether `device` has a profile (a target without one, Syntakt, builds plain) */
  has(device) {
    return device in this.#targets;
  }

  /**
   * The key of `device` on this tree. `gen` is the core of the device (`both`: the DN2 core), `gen2` the DT2 core of `both`; the target's own by default.
   * @returns {{ components: Record<string, string>, key: string, files: number, packages: string[] }}
   */
  compute(device, cores = {}) {
    const { gen, gen2 } = this.#cores.select(device, cores);
    const graph = this.#graphs.load(device, this.#targets[device]);
    const sources = createHash('sha256');
    let files = 0;
    for (const rel of graph.packages) {
      const { digest, count } = this.#digests.tree(join(this.#root, rel), this.#root, new Set(['gen']));
      sources.update(`${rel}\0${digest}\n`);
      files += count;
    }
    const first = this.#digests.treeIfPresent(gen, gen);
    files += first.count;
    /** @type {Record<string, string>} */
    const components = {
      sources: sources.digest('hex'),
      locked: graph.locked,
      generated: first.digest,
      rustc: sha256Text(this.#toolchain.rustcVersion()),
      triple: this.#toolchain.triple,
      features: this.#targets[device].features,
      workload: APP_WORKLOAD,
      flags_template: FLAGS_TEMPLATE,
    };
    const planWorkload = targetOf(device).planWorkload;
    if (planWorkload) components.workload = dt2WorkloadName(this.#workloads()[planWorkload]);
    const { cores: engines } = targetOf(device);
    if (engines.length > 1) {
      const second = this.#digests.treeIfPresent(gen2, gen2);
      files += second.count;
      components.generated2 = second.digest;
      components.workload = BOTH_WORKLOAD + (this.#resetFixture() ? `+${engines[0]}-reset` : '');
      components.devices = `generated=${engines[0]},generated2=${engines[1]}`;
    }
    this.#digests.save();
    return { components, key: keyOf(components), files, packages: graph.packages };
  }

  /** @returns {string} the digest of the desktop crate's code. It decides whether a dn2 training is current; it is not part of the key. */
  desktopDigest() {
    const desktopDir = this.#desktopDir;
    const top = join(this.#root, desktopDir);
    const outer = createHash('sha256');
    for (const path of this.#digests.list(top)) {
      const rel = path.slice(top.length + 1);
      if (!DESKTOP_NON_CODE.has(rel.split('/')[0])) outer.update(`${desktopDir}/${rel}\0${this.#digests.file(path)}\n`);
    }
    this.#digests.save();
    return outer.digest('hex');
  }
}
