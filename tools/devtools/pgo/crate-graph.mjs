// The crates of the binary a profile is trained on and used by, from `cargo metadata --locked`: the local emulation crates (they shape hot code)
// and the digest of every crate of the graph as resolved (name, version, source, features). A crate or lock entry outside the graph cannot change
// the binary, so it does not move the key. The answer is kept per worktree in `dist/pgo-graph-<device>.json` under the digest of what it reads.
import { createHash } from 'node:crypto';
import { dirname, join, relative } from 'node:path';
import { pythonJson, sha256Text } from './python-json.mjs';

// The core libraries are built apart from the host and trained with it: their crates shape the profile too.
const LIBRARY_CRATES = ['packages/emulator/sharc-gen', 'packages/emulator/sharc-core-lib'];
const cmp = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** The error of a `cargo metadata --locked` that failed: the same cause `cargo build --locked` stops on. */
export const lockedFailure = (manifest, stderr) =>
  `native PGO: Cargo.lock is out of date for ${manifest} (${stderr.trim().split('\n').at(-1) || 'cargo metadata failed'}). ` +
  'Update it with `cargo update -w` or a build that updates the lock, then retry';

/**
 * The graph of a `cargo metadata` document: its non-dev dependencies from the root, the repository directories of its local crates
 * (not under `apps/`: the UI shell does not shape hot code) and the digest of the lock entries.
 * @returns {{ packages: string[], locked: string }}
 */
export const graphOfMetadata = (doc, root) => {
  const info = new Map(doc.packages.map((p) => [p.id, p]));
  const nodes = new Map(doc.resolve.nodes.map((n) => [n.id, n]));
  const seen = new Set();
  const todo = [doc.resolve.root];
  while (todo.length) {
    const current = todo.pop();
    if (seen.has(current)) continue;
    seen.add(current);
    for (const dep of nodes.get(current).deps) if (dep.dep_kinds.some((k) => k.kind !== 'dev')) todo.push(dep.pkg);
  }
  const dirs = new Set(LIBRARY_CRATES);
  for (const id of seen)
    if (info.get(id).source === null) dirs.add(relative(root, dirname(info.get(id).manifest_path)));
  const entries = [...seen]
    .map((id) => [
      info.get(id).name,
      info.get(id).version,
      info.get(id).source ?? '',
      [...nodes.get(id).features].toSorted(cmp).join(','),
    ])
    .toSorted((a, b) => a.reduce((r, v, i) => r || cmp(v, b[i]), 0));
  return {
    packages: [...dirs].filter((d) => d.split('/')[0] !== 'apps').toSorted(cmp),
    locked: sha256Text(pythonJson(entries)),
  };
};

export class CrateGraph {
  #root;
  #toolchain;
  #files;
  #run;
  #listManifests;

  /**
   * @param {{ root: string, toolchain: import('./toolchain.mjs').Toolchain, files: import('./node-file-system.mjs').NodeFileSystem,
   *   run: (argv: string[]) => { status: number | null, stdout: string, stderr: string },
   *   listManifests: () => string[] }} options  `run`: a command in the repository root; `listManifests`: the Cargo.toml files of the tree (git)
   */
  constructor({ root, toolchain, files, run, listManifests }) {
    this.#root = root;
    this.#toolchain = toolchain;
    this.#files = files;
    this.#run = run;
    this.#listManifests = listManifests;
  }

  /** What the cached graph depends on: Cargo.lock, every Cargo.toml of the tree (a feature edit changes the graph without a lock edit) and the binary. */
  #inputs(binary) {
    const digest = createHash('sha256');
    digest.update(`${this.#files.readText(join(this.#root, 'Cargo.lock')) ?? ''}\0`);
    for (const name of this.#listManifests().toSorted(cmp)) {
      const text = this.#files.readText(join(this.#root, name));
      if (text !== undefined) digest.update(`${name}\0${text}\0`);
    }
    digest.update(`${binary.manifest}\0${binary.features}\0`);
    return digest.digest('hex');
  }

  /**
   * @param {string} device
   * @param {{ manifest: string, features: string }} binary the manifest and features the profile of `device` is trained on
   * @returns {{ packages: string[], locked: string }}
   * @throws {Error} with the fix when Cargo.lock is out of date
   */
  load(device, binary) {
    const inputs = this.#inputs(binary);
    const cache = join(this.#root, 'dist', `pgo-graph-${device}.json`);
    const saved = this.#files.readJson(cache);
    if (saved?.inputs === inputs) return { packages: saved.packages, locked: saved.locked };
    // The toolchain's own cargo, not the `rustup` proxy: a timeout kills the process that does the work, not a parent that leaves it running.
    const bin = join(this.#toolchain.directory(), 'bin');
    const done = this.#run([
      'env', `RUSTC=${join(bin, 'rustc')}`, join(bin, 'cargo'), 'metadata', '--format-version', '1', '--locked',
      '--manifest-path', binary.manifest, '--features', binary.features, '--filter-platform', this.#toolchain.triple,
    ]); // prettier-ignore
    if (done.status === null) {
      const seconds = done.timeoutMs === undefined ? '' : ` after ${Math.round(done.timeoutMs / 1000)}s`;
      throw new Error(`native PGO: cargo metadata timed out${seconds} for ${binary.manifest}`);
    }
    if (done.status !== 0) {
      const stderr = done.stderr ?? '';
      if (/lock/i.test(stderr)) throw new Error(lockedFailure(binary.manifest, stderr));
      throw new Error(
        `native PGO: cargo metadata failed for ${binary.manifest}: ${stderr.trim() || `exit ${done.status}`}`,
      );
    }
    const graph = graphOfMetadata(JSON.parse(done.stdout), this.#root);
    try {
      this.#files.writeAtomic(cache, JSON.stringify({ inputs, ...graph }));
    } catch {}
    return graph;
  }
}
