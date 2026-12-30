// The pinned Rust toolchain the profiles are made with: a Homebrew rustc has the same version string but another LLVM and cannot read them.
import { spawnSync } from 'node:child_process';
import { homedir } from 'node:os';
import { join } from 'node:path';

export class Toolchain {
  #name;
  #triple;
  #home;
  #files;
  #spawn;
  #platform;
  #arch;

  /**
   * @param {{ name: string, triple: string, files: import('./node-file-system.mjs').NodeFileSystem, env?: Record<string, string | undefined>,
   *   spawn?: typeof spawnSync, platform?: string, arch?: string }} options  `name`: the rustup toolchain (mise.toml), `triple`: the host triple of the PGO builds
   */
  constructor({
    name,
    triple,
    files,
    env = process.env,
    spawn = spawnSync,
    platform = process.platform,
    arch = process.arch,
  }) {
    this.#name = name;
    this.#triple = triple;
    this.#files = files;
    this.#home = env.RUSTUP_HOME || join(homedir(), '.rustup');
    this.#spawn = spawn;
    this.#platform = platform;
    this.#arch = arch;
  }

  get name() {
    return this.#name;
  }

  get triple() {
    return this.#triple;
  }

  /** PGO runs on macOS arm64 only. */
  get supportsPgo() {
    return this.#platform === 'darwin' && this.#arch === 'arm64';
  }

  /** @returns {string} the rustup directory of the toolchain */
  directory() {
    return join(this.#home, 'toolchains', `${this.#name}-${this.#triple}`);
  }

  /** @returns {boolean} whether rustup has the toolchain installed */
  installed() {
    return this.#files.isDir(this.directory());
  }

  /** @returns {string} the rustc of the toolchain: every build names it (RUSTC), or cargo takes the one on PATH, which may have another LLVM */
  rustc() {
    return join(this.directory(), 'bin', 'rustc');
  }

  /** @returns {string} the llvm-profdata of the toolchain, which merges the raw profiles of a training */
  profdata() {
    return join(this.directory(), 'lib', 'rustlib', this.#triple, 'bin', 'llvm-profdata');
  }

  /** @returns {Record<string, string | undefined>} `env` for a host build: the toolchain's rustc, no RUSTFLAGS and no generated core (a host links none) */
  buildEnv(env) {
    const out = { ...env, RUSTC: this.rustc() };
    for (const name of ['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'SHARC_GEN_DIR']) delete out[name];
    return out;
  }

  /** @returns {string} the `rustc -vV` text of the toolchain */
  rustcVersion() {
    return this.#spawn(join(this.directory(), 'bin', 'rustc'), ['-vV'], { encoding: 'utf8' }).stdout ?? '';
  }
}
