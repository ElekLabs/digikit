// The generated SHARC core a profile is keyed with, per training target: the one resolution of training, lookup and builds (a pure lookup).
//   dn2   SHARC_GEN_DIR (relative to the repository root), else the DN2 default
//   dt2   SHARC_GEN_DIR_DT2, else the core registered for the DT2 ready DSP image (out/native/gen-index.json)
//   both  the DN2 core (SHARC_GEN_DIR_DN2, else SHARC_GEN_DIR, else the one registered for the DN2 image, else the default) and the DT2 core
import { isAbsolute, join } from 'node:path';

export const BOTH = 'both';

/** A generated core that cannot be found: the message names the fix. */
export class MissingCore extends Error {}

const NO_DT2_CORE =
  'no generated DT2 core registered for the DT2 DSP image (mise run perf:aot -- dt2 --card-image IMG, or set SHARC_GEN_DIR_DT2)';

export class GeneratedCores {
  #root;
  #env;
  #files;
  #defaultDir;
  #imageOf;

  /**
   * @param {{ root: string, env: Record<string, string | undefined>, files: import('./node-file-system.mjs').NodeFileSystem, defaultDir: string,
   *   imageOf: (device: string) => string }} options  `imageOf`: the packed DSP image of the ready state of a device
   */
  constructor({ root, env, files, defaultDir, imageOf }) {
    this.#root = root;
    this.#env = env;
    this.#files = files;
    this.#defaultDir = defaultDir;
    this.#imageOf = imageOf;
  }

  /** @returns {string | undefined} the core registered for a packed DSP image (by the image's sha256), if its directory exists */
  registered(image) {
    try {
      const found = this.#files.readJson(join(this.#root, 'out', 'native', 'gen-index.json'))?.[
        this.#files.sha256(image)
      ];
      return found && this.#files.isDir(found) ? found : undefined;
    } catch {
      return undefined;
    }
  }

  #launcherDir() {
    const configured = this.#env.SHARC_GEN_DIR;
    if (!configured) return this.#defaultDir;
    return isAbsolute(configured) ? configured : join(this.#root, configured);
  }

  #dt2() {
    return this.#env.SHARC_GEN_DIR_DT2 || this.registered(this.#imageOf('dt2'));
  }

  /** @returns {[string, string]} the DN2 and DT2 cores of `both` @throws {MissingCore} when one is missing */
  both() {
    const gen1 =
      this.#env.SHARC_GEN_DIR_DN2 ||
      this.#env.SHARC_GEN_DIR ||
      this.registered(this.#imageOf('dn2')) ||
      this.#defaultDir;
    const gen2 = this.#dt2();
    if (!gen2) throw new MissingCore(NO_DT2_CORE);
    for (const [name, gen] of [
      ['DN2', gen1],
      ['DT2', gen2],
    ])
      if (!this.#files.isDir(gen)) throw new MissingCore(`generated ${name} core not found: ${gen}`);
    return [gen1, gen2];
  }

  /** @returns {string} the core a profile of `device` is keyed with @throws {MissingCore} when there is none */
  forDevice(device) {
    if (device === BOTH) return this.both()[0];
    if (device !== 'dt2') return this.#launcherDir();
    const found = this.#dt2();
    if (!found) throw new MissingCore(NO_DT2_CORE);
    return found;
  }

  /**
   * The cores a key of `device` is computed with: the ones the caller names, else the target's own (`both`: both cores).
   * @returns {{ gen: string, gen2: string | undefined }}
   * @throws {MissingCore} when a core is unknown
   */
  select(device, { gen, gen2 } = {}) {
    if (device !== BOTH) return { gen: gen || this.forDevice(device), gen2: undefined };
    const [dn2, dt2] = this.both();
    return { gen: gen || dn2, gen2: gen2 || dt2 };
  }

  /** @returns {string} the core the daemon of `device` is built with: SHARC_GEN_DIR_<DEVICE>, SHARC_GEN_DIR, the registered one, the default (it selects the profile only) */
  forDaemon(device, image) {
    const configured = this.#env[`SHARC_GEN_DIR_${device.toUpperCase()}`] || this.#env.SHARC_GEN_DIR;
    if (configured) return isAbsolute(configured) ? configured : join(this.#root, configured);
    return this.registered(image) ?? this.#defaultDir;
  }
}
