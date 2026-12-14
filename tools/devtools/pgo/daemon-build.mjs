// The profile-guided `digi-emud` of the patchkit proofs: the daemon the proofs drive, built with the PGO profile of its device. It holds no generated
// core (it loads the core library of its device from the store); the profile is chosen by the daemon's core (`daemonCore`), so a profile that is a little
// stale still applies (LLVM drops the data of functions whose code changed). It builds into its own target dir, never the launcher's `pgo-use`.
import { join } from 'node:path';

const BINARY = 'digi-emud';
const MANIFEST = 'packages/emulator/control/Cargo.toml';
const FEATURES = 'sharc,play';

export class DaemonBuild {
  #resolver;
  #daemonCore;
  #toolchain;
  #files;
  #exec;
  #targetDir;
  #env;

  /**
   * @param {{ resolver: import('./profile-resolver.mjs').ProfileResolver, daemonCore: (device: string) => string, toolchain: import('./toolchain.mjs').Toolchain,
   *   files: import('./node-file-system.mjs').NodeFileSystem, exec: (argv: string[], options?: { env?: object, label?: string }) => { status: number | null, stderr: string },
   *   targetDir: (gen: string, variant: string) => string, env: Record<string, string | undefined> }} options
   *   `exec`: runs a command (`label`: under the build lock); `targetDir`: the cargo target dir of a variant (no generated core)
   */
  constructor({ resolver, daemonCore, toolchain, files, exec, targetDir, env }) {
    this.#resolver = resolver;
    this.#daemonCore = daemonCore;
    this.#toolchain = toolchain;
    this.#files = files;
    this.#exec = exec;
    this.#targetDir = targetDir;
    this.#env = env;
  }

  /** @returns {string} where the build of `device` leaves the daemon (it may not exist yet) */
  binaryPath(device) {
    return join(this.#targetDir('', `pgo-emud-${device}`), this.#toolchain.triple, 'release', BINARY);
  }

  /**
   * Build the daemon of `device` with its profile; cargo does nothing when the sources have not changed.
   * @returns {string} the binary
   * @throws {Error} when the device has no profile (the message names the fix) or the build fails
   */
  build(device) {
    const decision = this.#resolver.resolve(device, { gen: this.#daemonCore(device) });
    if (decision.error) throw new Error(decision.error);
    if (!decision.flags) throw new Error(`no PGO profile for ${device} (${decision.detail})`);
    const argv = [
      'rustup', 'run', this.#toolchain.name, 'cargo', 'build', '--release', '--locked', '--manifest-path', MANIFEST,
      '--bin', BINARY, '--features', FEATURES, '--target', this.#toolchain.triple, '--target-dir', this.#targetDir('', `pgo-emud-${device}`),
    ]; // prettier-ignore
    const env = { ...this.#toolchain.buildEnv(this.#env), RUSTFLAGS: decision.flags };
    const done = this.#exec(argv, { env, label: `pgo daemon build ${device}` });
    if (done.status !== 0)
      throw new Error(`daemon build failed:\n${(done.stderr ?? '').split('\n').slice(-30).join('\n')}`);
    const binary = this.binaryPath(device);
    if (!this.#files.isFile(binary)) throw new Error(`build left no binary at ${binary}`);
    return binary;
  }
}
