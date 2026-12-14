// The instrumented builds of a training: the host binary (`-Cprofile-generate`) and the core library of each device.
// The host target dir is fixed per training target, and so is the `-Cprofile-generate=` directory in the flags, so cargo keeps its builds between
// trainings (a new path would rebuild every crate). Nothing is written to that directory: a training names its own output through
// LLVM_PROFILE_FILE, which wins. The core library is built and stored by tools/devtools/core_store.py (`instrument`), once per key for the clone.
import { join } from 'node:path';

const VARIANTS = { dn2: 'pgo-instrument', dt2: 'pgo-dt2-instrument', both: 'pgo-both-instrument' };
const DESKTOP_PACKAGE = 'digiemu-desktop';
const COUPLED_BINARY = 'coupled-run';
const DESKTOP_BINARY = 'digikit';

/** @returns {string} the app binary named by cargo's JSON messages, or an error when there is not exactly one */
export const desktopBinary = (messages) => {
  const found = [];
  for (const line of messages.split('\n')) {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      continue;
    }
    if (
      message.reason === 'compiler-artifact' &&
      message.executable &&
      !message.profile?.test &&
      (message.target?.kind ?? []).includes('bin') &&
      String(message.package_id).includes(DESKTOP_PACKAGE)
    )
      found.push(message.executable);
  }
  if (found.length !== 1) throw new Error(`expected one ${DESKTOP_PACKAGE} app binary, found ${JSON.stringify(found)}`);
  return found[0];
};

export class InstrumentedBuild {
  #root;
  #targets;
  #toolchain;
  #files;
  #exec;
  #targetDir;
  #env;

  /**
   * @param {{ root: string, targets: Record<string, { manifest: string, features: string }>, toolchain: import('./toolchain.mjs').Toolchain,
   *   files: import('./node-file-system.mjs').NodeFileSystem, exec: (argv: string[], options?: { env?: object, label?: string }) => { status: number | null, stdout: string, stderr: string },
   *   targetDir: (gen: string, variant: string) => string, env: Record<string, string | undefined> }} options
   *   `exec`: runs a command (`label`: under the build lock); `targetDir`: the cargo target dir of a variant (no generated core)
   */
  constructor({ root, targets, toolchain, files, exec, targetDir, env }) {
    this.#root = root;
    this.#targets = targets;
    this.#toolchain = toolchain;
    this.#files = files;
    this.#exec = exec;
    this.#targetDir = targetDir;
    this.#env = env;
  }

  /** @returns {string} the `-Cprofile-generate=` directory of the host build of a target (also the flag recorded with the profile) */
  rawFlag(device) {
    return join(this.#targetDir('', VARIANTS[device]), 'profraw');
  }

  /**
   * Build the host binary of a training target instrumented.
   * @returns {string} the binary
   */
  host(device, log) {
    const { manifest, features } = this.#targets[device];
    const desktop = device === 'dn2';
    if (desktop && !this.#files.isFile(join(this.#root, 'apps/desktop/ui/dist/index.html')))
      throw new Error('apps/desktop/ui/dist is missing: run `mise run workbench:inputs`');
    const target = this.#targetDir('', VARIANTS[device]);
    this.#files.makeDir(this.rawFlag(device));
    const triple = this.#toolchain.triple;
    const argv = [
      'rustup', 'run', this.#toolchain.name, 'cargo', 'build', '--release', '--locked', '--manifest-path', manifest,
      '--features', features, '--bin', desktop ? DESKTOP_BINARY : COUPLED_BINARY, '--target', triple, '--target-dir', target,
      ...(desktop ? ['--message-format=json'] : []),
    ]; // prettier-ignore
    const env = { ...this.#toolchain.buildEnv(this.#env), RUSTFLAGS: `-Cprofile-generate=${this.rawFlag(device)}` };
    const done = this.#exec(argv, { env, label: 'pgo cargo build' });
    this.#files.writeText(log, done.stderr ?? '');
    if (done.status !== 0)
      throw new Error(
        `instrumented build failed (see ${log}):\n${(done.stderr ?? '').split('\n').slice(-30).join('\n')}`,
      );
    const binary = desktop ? desktopBinary(done.stdout) : join(target, triple, 'release', COUPLED_BINARY);
    if (!this.#files.isFile(binary)) throw new Error(`build left no binary at ${binary}`);
    return binary;
  }

  /**
   * The instrumented core library of a device, built by the core store on a miss (its own log).
   * @returns {string} the library
   */
  library(device, gen, log) {
    const done = this.#exec(
      [
        'uv',
        'run',
        'python',
        '-m',
        'tools.devtools.core_store',
        'instrument',
        '--device',
        device,
        '--gen',
        gen,
        '--log',
        log,
      ],
      { env: this.#env },
    );
    const library = (done.stdout ?? '').trim().split('\n').pop();
    if (done.status !== 0 || !library || !this.#files.isFile(library))
      throw new Error(
        `instrumented ${device} core library failed (see ${log}):\n${(done.stderr || done.stdout || '').trim().split('\n').slice(-12).join('\n')}`,
      );
    return library;
  }
}
