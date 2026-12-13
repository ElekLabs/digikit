// The PGO objects of a repository wired together: the one place that knows the paths, the environment and the processes. `wb pgo`, the daemon key
// (tools/nx/emud-key.mjs) and the workbench launch use these objects; each holds one concern (see the module headers in this folder).
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { acceptanceCells } from '../../nx/device-files.mjs';
import { DEFAULT_GENERATED, ROOT, TOOLCHAIN } from '../../nx/rust-env.mjs';
import { CrateGraph } from './crate-graph.mjs';
import { GeneratedCores } from './generated-cores.mjs';
import { NodeFiles } from './node-files.mjs';
import { ProfileKey } from './profile-key.mjs';
import { ProfileResolver } from './profile-resolver.mjs';
import { ProfileStore } from './profile-store.mjs';
import { DESKTOP_MANIFEST, TARGETS } from './targets.mjs';
import { Toolchain } from './toolchain.mjs';
import { TreeDigest } from './tree-digest.mjs';

const IMAGE = 'digi-audio-dn2-image.bin';

/** @returns {string} the host triple of the PGO builds: tools/emulator/digi_env.py TRIPLE, the one owner */
const tripleOf = (files, root) => {
  const found = /^TRIPLE\s*=\s*"([^"]+)"/m.exec(files.readText(join(root, 'tools/emulator/digi_env.py')) ?? '');
  if (!found) throw new Error('pgo: no TRIPLE in tools/emulator/digi_env.py');
  return found[1];
};

export class Pgo {
  /** @type {Toolchain} */ toolchain;
  /** @type {GeneratedCores} */ cores;
  /** @type {ProfileStore} */ store;
  /** @type {ProfileKey} */ keys;
  /** @type {ProfileResolver} */ resolver;
  #root;
  #env;
  #cells;

  /** @param {{ root?: string, env?: Record<string, string | undefined> }} options */
  constructor({ root = ROOT, env = process.env } = {}) {
    const files = new NodeFiles();
    const triple = tripleOf(files, root);
    const run = (argv) => spawnSync(argv[0], argv.slice(1), { cwd: root, encoding: 'utf8', maxBuffer: 1 << 30 });
    this.#root = root;
    this.#env = env;
    this.#cells = acceptanceCells(root);
    this.toolchain = new Toolchain({ name: TOOLCHAIN, triple, files, env });
    this.cores = new GeneratedCores({
      root,
      env,
      files,
      defaultDir: DEFAULT_GENERATED,
      imageOf: (device) => this.#readyImage(device),
    });
    this.store = new ProfileStore({ root: this.#storeRoot(run), triple, files });
    const graphs = new CrateGraph({
      root,
      toolchain: this.toolchain,
      files,
      run,
      listManifests: () =>
        run(['git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', '*Cargo.toml'])
          .stdout.split('\0')
          .filter(Boolean),
    });
    const digests = new TreeDigest({ files, cachePath: join(root, 'out', 'native', 'pgo', 'hash-cache.json') });
    this.keys = new ProfileKey({
      root,
      targets: TARGETS,
      graphs,
      digests,
      toolchain: this.toolchain,
      workloads: files.readJson(join(root, 'tests', 'scenarios', 'pgo-train.json')),
      resetFixture: () =>
        files.readJson(join(root, 'out', 'fixtures', 'runtime', 'dn2-reset', 'provenance.json'))?.state === 'reset',
      desktopDir: dirname(DESKTOP_MANIFEST),
      cores: this.cores,
    });
    this.resolver = new ProfileResolver({
      store: this.store,
      keys: this.keys,
      cores: this.cores,
      toolchain: this.toolchain,
      files,
      env,
    });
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
    return this.cores.forDaemon(device, join(override || join(this.#root, cell?.ready ?? ''), IMAGE));
  }
}
