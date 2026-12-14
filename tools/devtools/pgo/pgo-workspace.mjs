// The PGO objects of a repository wired together: the one place that knows the paths and the environment. `wb pgo`, the daemon key
// (tools/nx/emud-key.mjs), the gate and the workbench launch use these objects; each holds one concern (see the module headers in this folder).
// The side effects (files, processes, the environment, the acceptance cells) come in as arguments; `forHost` builds them for this machine. Building the
// workspace touches nothing: the store directory, the training plan and the cache are read when a command first needs them.
import { dirname, join } from 'node:path';
import { acceptanceCells } from '../../nx/device-files.mjs';
import { DEFAULT_GENERATED, TOOLCHAIN, TRIPLE } from '../../nx/rust-env.mjs';
import { CrateGraph } from './crate-graph.mjs';
import { GeneratedCores } from './generated-cores.mjs';
import { hostSeams } from './host-seams.mjs';
import { PgoReport } from './pgo-report.mjs';
import { ProfileKey } from './profile-key.mjs';
import { ProfileResolver } from './profile-resolver.mjs';
import { ProfileStore } from './profile-store.mjs';
import { DESKTOP_MANIFEST, TARGETS } from './training-targets.mjs';
import { Toolchain } from './toolchain.mjs';

const IMAGE = 'digi-audio-dn2-image.bin';

export class PgoWorkspace {
  #toolchain;
  #cores;
  #store;
  #keys;
  #resolver;
  #report;
  #root;
  #env;
  #cells;
  #run;

  /**
   * @param {{ root: string, env: Record<string, string | undefined>, files: import('./node-file-system.mjs').NodeFileSystem, digests: import('./tree-digest.mjs').TreeDigest, run: (argv: string[]) => { status: number | null, stdout: string },
   *   triple: string, toolchainName: string, defaultCore: string, cells: { dev: string, ver?: string, ready?: string }[], spawn?: typeof import('node:child_process').spawnSync,
   *   platform?: string, arch?: string }} options  `run`: runs a command in the repository (git, cargo); `digests`: the tree digests of the key
   */
  constructor({ root, env, files, digests, run, triple, toolchainName, defaultCore, cells, spawn, platform, arch }) {
    this.#root = root;
    this.#env = env;
    this.#cells = cells;
    this.#run = run;
    this.#toolchain = new Toolchain({ name: toolchainName, triple, files, env, spawn, platform, arch });
    this.#cores = new GeneratedCores({
      root,
      env,
      files,
      defaultDir: defaultCore,
      imageOf: (device) => this.#readyImage(device),
    });
    this.#store = new ProfileStore({
      root: () => this.#storeRoot(run),
      triple,
      files,
      ancestry: (commit) => this.ancestry(commit),
    });
    const graphs = new CrateGraph({
      root,
      toolchain: this.#toolchain,
      files,
      run,
      listManifests: () =>
        run(['git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', '*Cargo.toml'])
          .stdout.split('\0')
          .filter(Boolean),
    });
    this.#keys = new ProfileKey({
      root,
      targets: TARGETS,
      graphs,
      digests,
      toolchain: this.#toolchain,
      workloads: () => files.readJson(join(root, 'tests', 'scenarios', 'pgo-train.json')),
      resetFixture: () =>
        files.readJson(join(root, 'out', 'fixtures', 'runtime', 'dn2-reset', 'provenance.json'))?.state === 'reset',
      desktopDir: dirname(DESKTOP_MANIFEST),
      cores: this.#cores,
    });
    this.#resolver = new ProfileResolver({
      store: this.#store,
      keys: this.#keys,
      cores: this.#cores,
      toolchain: this.#toolchain,
      files,
      env,
    });
    this.#report = new PgoReport({
      resolver: this.#resolver,
      store: this.#store,
      keys: this.#keys,
      cores: this.#cores,
      realpath: (path) => files.realpath(path),
    });
  }

  /**
   * The workspace of this machine: node:fs, spawnSync in the repository. `deadlineMs` bounds all the commands of the workspace together, counted from
   * this call: a hung cargo, or a read that takes too long over several commands, ends with an error.
   * @param {{ root?: string, env?: Record<string, string | undefined>, deadlineMs?: number, seams?: ReturnType<typeof hostSeams> }} [options]
   *   `seams`: the effects to use (default: those of this machine; `wb pgo train` shares its own with the trainer)
   */
  static forHost({ root, env = process.env, deadlineMs, seams = hostSeams({ root, deadlineMs }) } = {}) {
    return new PgoWorkspace({
      ...seams,
      env,
      triple: TRIPLE,
      toolchainName: TOOLCHAIN,
      defaultCore: DEFAULT_GENERATED,
      cells: acceptanceCells(seams.root),
    });
  }

  /** @returns {boolean} whether `commit` is origin/main or an ancestor of it: the one git query behind every on-main decision */
  ancestry(commit) {
    return this.#run(['git', 'merge-base', '--is-ancestor', commit, 'origin/main']).status === 0;
  }

  get toolchain() {
    return this.#toolchain;
  }

  get cores() {
    return this.#cores;
  }

  get store() {
    return this.#store;
  }

  get keys() {
    return this.#keys;
  }

  get resolver() {
    return this.#resolver;
  }

  get report() {
    return this.#report;
  }

  #storeRoot(run) {
    if (this.#env.DIGI_PGO_PROFILE_STORE) return this.#env.DIGI_PGO_PROFILE_STORE;
    const done = run(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir']);
    if (done.status !== 0) throw new Error('pgo: not inside a git checkout');
    return join(done.stdout.trim(), 'pgo-profiles');
  }

  /** The packed DSP image of the ready state of a device (DIGI_EMU_READY_DIR[_<DEVICE>], DIGI_EMU_DSP_IMAGE for dn2). */
  #readyImage(device) {
    if (device === 'dn2' && this.#env.DIGI_EMU_DSP_IMAGE) return this.#env.DIGI_EMU_DSP_IMAGE;
    const override = this.#env[device === 'dn2' ? 'DIGI_EMU_READY_DIR' : `DIGI_EMU_READY_DIR_${device.toUpperCase()}`];
    return join(this.#root, override || this.#cells.find((c) => c.dev === device)?.ready || '', IMAGE);
  }

  /** @returns {string} the generated core the daemon of `device` is built with: it selects the profile only */
  daemonCore(device) {
    const cell = this.#cells.find((c) => c.dev === device);
    const override = this.#env[`DIGI_PK_READY_${device.toUpperCase()}_${String(cell?.ver ?? '').replace('.', '')}`];
    return this.#cores.forDaemon(device, join(override || join(this.#root, cell?.ready ?? ''), IMAGE));
  }
}
