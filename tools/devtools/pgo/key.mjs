// The PGO profile key: which inputs a trained profile belongs to. The key is a sha256 over the local crates of the binary the profile is trained on
// and used by, their lock entries, the generated SHARC core(s), the rustc version, the triple, the features, the workload name and the flags template.
// Profiles already in the store were keyed by the Python tool this replaces (tools/emulator/native_pgo.py): the bytes hashed here are the same.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, renameSync, statSync, unlinkSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { BOTH, ROOT, TOOLCHAIN, TRIPLE, rustcVersion, stateDir, resetFixturePresent } from './env.mjs';
import { sha256File } from '../../nx/digest.mjs';

export const MANIFEST_PATH = 'apps/desktop/src-tauri/Cargo.toml';
const COUPLED_MANIFEST = 'packages/emulator/coupled/Cargo.toml';
// The features of the PGO use build (the run-time ColdFire profile compiled in, switched off): training builds the same set.
export const FEATURES = 'sharc,play,cf-profile';
export const FLAGS_TEMPLATE = '-Cprofile-use={profdata}';
const WORKLOAD = 'desktop-bin';
const BOTH_WORKLOAD = 'both-v1';
// The binary a device's profile is trained on and used by: manifest and features. dn2 trains on the desktop app; dt2 and both on coupled-run.
const BINARIES = { dn2: [MANIFEST_PATH, FEATURES], dt2: [COUPLED_MANIFEST, FEATURES], [BOTH]: [COUPLED_MANIFEST, FEATURES] };
// Crates of the core libraries (not in the host's build graph): their code shapes the profile too.
const LIBRARY_CRATES = ['packages/emulator/sharc-gen', 'packages/emulator/sharc-core-lib'];
const SKIP_DIRS = new Set(['target', 'out', '.git', 'node_modules']);
const SKIP_FILES = new Set(['.DS_Store']);
// Top-level entries of the desktop crate that are no compiled code.
const DESKTOP_NON_CODE = new Set(['gen', 'icons', 'project.json']);
const DESKTOP_DIR = dirname(MANIFEST_PATH);

const cmp = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
export const sha256Text = (text) => createHash('sha256').update(text).digest('hex');

/** json.dumps of Python: `, ` and `: ` separators, optional sorted keys, every non-ASCII character escaped. */
export const pyJson = (value, sortKeys = false) => {
  const text = (v) =>
    Array.isArray(v)
      ? `[${v.map(text).join(', ')}]`
      : v && typeof v === 'object'
        ? `{${(sortKeys ? Object.keys(v).sort(cmp) : Object.keys(v)).map((k) => `${text(k)}: ${text(v[k])}`).join(', ')}}`
        : JSON.stringify(v);
  return text(value).replace(/[^\x20-\x7e]/g, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`);
};

/** The workload lists of the trainings (tests/scenarios/pgo-train.json). */
export const workloads = () => JSON.parse(readFileSync(join(ROOT, 'tests/scenarios/pgo-train.json'), 'utf8'));
const dt2WorkloadName = () =>
  'coupled-run-dt2:' + workloads().dt2.map(([file, names]) => `${file}=${names.join('+')}`).join(',');

/** The workload name of the key: the two-core profile names the reset input when that is trained. */
export const bothWorkloadName = (withReset) => BOTH_WORKLOAD + (withReset ? '+dn2-reset' : '');

/** sha256 of files, memoised on (size, mtime) in a JSON cache that only saves time. */
export class FileHasher {
  constructor(cachePath) {
    this.cachePath = cachePath;
    try {
      this.old = JSON.parse(readFileSync(cachePath, 'utf8'));
    } catch {
      this.old = {};
    }
    this.fresh = {};
  }
  digest(path) {
    const st = statSync(path, { bigint: true });
    const hit = this.old[path];
    if (hit && String(hit[0]) === String(st.size) && String(hit[1]) === String(st.mtimeNs)) {
      this.fresh[path] = hit;
      return hit[2];
    }
    const sha = sha256File(path);
    this.fresh[path] = [String(st.size), String(st.mtimeNs), sha];
    return sha;
  }
  save() {
    if (JSON.stringify(this.fresh) === JSON.stringify(this.old)) return;
    // The cache file is shared by all lanes: a unique temp file and a rename, so a concurrent writer cannot remove ours.
    const tmp = `${this.cachePath}.${process.pid}.tmp`;
    try {
      mkdirSync(dirname(this.cachePath), { recursive: true });
      writeFileSync(tmp, JSON.stringify(this.fresh));
      renameSync(tmp, this.cachePath);
    } catch {
      try {
        unlinkSync(tmp);
      } catch {}
    }
  }
}

/** The files below `top` in the order of a top-down walk: a directory's files by name, then its subdirectories by name. Symlinked directories are not walked. */
export const treeFiles = (top) => {
  const found = [];
  const walk = (dir) => {
    let entries;
    try {
      entries = readdirSync(dir, { withFileTypes: true });
    } catch {
      return;
    }
    const dirs = [];
    const files = [];
    for (const e of entries) {
      let isDir = e.isDirectory();
      if (e.isSymbolicLink()) {
        try {
          isDir = statSync(join(dir, e.name)).isDirectory();
        } catch {
          isDir = false;
        }
        if (isDir) continue;
      }
      if (isDir) {
        if (!SKIP_DIRS.has(e.name)) dirs.push(e.name);
      } else if (!SKIP_FILES.has(e.name)) files.push(e.name);
    }
    for (const name of files.sort(cmp)) found.push(join(dir, name));
    for (const name of dirs.sort(cmp)) walk(join(dir, name));
  };
  walk(top);
  return found;
};

const DIGEST_ATTEMPTS = 3;

/** Digest of (relative path, sha256) over a tree; `skipTop` names top-level dirs to leave out. Another lane may rewrite a shared tree, so a file that
 * vanishes before it is hashed makes the whole tree be listed and hashed again; a tree that still changes is an error, never a partial digest. */
export const treeDigest = (hasher, top, base, skipTop = new Set()) => {
  let gone = '';
  for (let attempt = 0; attempt < DIGEST_ATTEMPTS; attempt++) {
    try {
      const outer = createHash('sha256');
      let count = 0;
      for (const path of treeFiles(top)) {
        const parts = relative(top, path).split('/');
        if (skipTop.has(parts[0]) && parts.length > 1) continue;
        outer.update(`${relative(base, path)}\0${hasher.digest(path)}\n`);
        count += 1;
      }
      return [outer.digest('hex'), count];
    } catch (err) {
      if (err?.code !== 'ENOENT') throw err;
      gone = err.path;
    }
  }
  throw new Error(
    `tree changing under a concurrent writer: ${top} (missing ${gone}) after ${DIGEST_ATTEMPTS} attempts; wait for the other writer and rerun`,
  );
};

/** Digest of the desktop crate's code inputs. It decides whether a dn2 training is current; it is not part of the key. */
export const desktopDigest = (hasher) => {
  const top = join(ROOT, DESKTOP_DIR);
  const outer = createHash('sha256');
  for (const path of treeFiles(top))
    if (!DESKTOP_NON_CODE.has(relative(top, path).split('/')[0]))
      outer.update(`${relative(ROOT, path)}\0${hasher.digest(path)}\n`);
  return outer.digest('hex');
};

export const lockedFailure = (manifest, stderr) =>
  `native PGO: Cargo.lock is out of date for ${manifest} (${stderr.trim().split('\n').at(-1) || 'cargo metadata failed'}). ` +
  'Update it with `cargo update -w` or a build that updates the lock, then retry';

/** The resolved graph of the binary of `device` for TRIPLE, without dev dependencies: its local emulation crates (repository-relative
 * directories) and `locked`, the digest of every crate of the graph as resolved (name, version, source, features). */
const binaryGraph = (device) => {
  const [manifest, features] = BINARIES[device];
  const done = spawnSync(
    'rustup',
    ['run', TOOLCHAIN, 'cargo', 'metadata', '--format-version', '1', '--locked', '--manifest-path', manifest, '--features', features, '--filter-platform', TRIPLE],
    { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 30 },
  );
  if (done.status !== 0) throw new Error(lockedFailure(manifest, done.stderr ?? ''));
  const doc = JSON.parse(done.stdout);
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
  for (const pkg of seen) if (info.get(pkg).source === null) dirs.add(relative(ROOT, dirname(info.get(pkg).manifest_path)));
  const entries = [...seen]
    .map((pkg) => [info.get(pkg).name, info.get(pkg).version, info.get(pkg).source ?? '', [...nodes.get(pkg).features].sort(cmp).join(',')])
    .sort((a, b) => a.reduce((r, v, i) => r || cmp(v, b[i]), 0));
  // the UI shell under apps/ does not shape hot code: LLVM ignores profile data of functions whose CFG changed
  return { packages: [...dirs].filter((d) => d.split('/')[0] !== 'apps').sort(cmp), locked: sha256Text(pyJson(entries)) };
};

/** `binaryGraph` of this tree without a `cargo metadata` call when nothing changed: kept in `dist/pgo-graph-<device>.json` (per worktree) under the
 * digest of Cargo.lock, every Cargo.toml of the tree, the binary and this file. */
export const treeGraph = (device) => {
  const digest = createHash('sha256');
  digest.update(Buffer.concat([readFileSync(join(ROOT, 'Cargo.lock')), Buffer.from([0])]));
  const listed = spawnSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', '*Cargo.toml'], {
    cwd: ROOT,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  }).stdout;
  for (const name of listed.split('\0').filter(Boolean).sort(cmp)) {
    try {
      digest.update(Buffer.concat([Buffer.from(`${name}\0`), readFileSync(join(ROOT, name)), Buffer.from([0])]));
    } catch {}
  }
  digest.update(`${BINARIES[device].join('\0')}\0`);
  digest.update(readFileSync(fileURLToPath(import.meta.url)));
  const key = digest.digest('hex');
  const cache = join(ROOT, 'dist', `pgo-graph-${device}.json`);
  try {
    const saved = JSON.parse(readFileSync(cache, 'utf8'));
    if (saved.key === key) return { packages: saved.packages, locked: saved.locked };
  } catch {}
  const graph = binaryGraph(device);
  const partial = `${cache}.${process.pid}.part`;
  try {
    mkdirSync(dirname(cache), { recursive: true });
    writeFileSync(partial, JSON.stringify({ key, ...graph }));
    renameSync(partial, cache);
  } catch {
    try {
      unlinkSync(partial);
    } catch {}
  }
  return graph;
};

const isDir = (path) => {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
};

/** The key components of `device` on this tree: [components, files hashed]. `gen` is the core of the device (for `both` the DN2 core), `gen2` the DT2 core of `both`. */
export const keyComponents = (device, gen, hasher, gen2) => {
  const graph = treeGraph(device);
  const outer = createHash('sha256');
  let files = 0;
  for (const rel of graph.packages) {
    const [digest, count] = treeDigest(hasher, join(ROOT, rel), ROOT, new Set(['gen']));
    outer.update(`${rel}\0${digest}\n`);
    files += count;
  }
  const [genDigest, genCount] = isDir(gen) ? treeDigest(hasher, gen, gen) : ['absent', 0];
  files += genCount;
  const components = {
    sources: outer.digest('hex'),
    locked: graph.locked,
    generated: genDigest,
    rustc: sha256Text(rustcVersion()),
    triple: TRIPLE,
    features: FEATURES,
    workload: WORKLOAD,
    flags_template: FLAGS_TEMPLATE,
  };
  if (device === 'dt2') components.workload = dt2WorkloadName();
  if (device === BOTH) {
    const [gen2Digest, gen2Count] = isDir(gen2) ? treeDigest(hasher, gen2, gen2) : ['absent', 0];
    files += gen2Count;
    components.generated2 = gen2Digest;
    components.workload = bothWorkloadName(resetFixturePresent());
    components.devices = 'generated=dn2,generated2=dt2';
  }
  return [components, files];
};

export const keyOf = (components) => sha256Text(pyJson(components, true));

export const hashCache = (device) => new FileHasher(join(stateDir(device), 'hash-cache.json'));
export const hasPgo = (device) => device in BINARIES;
export const graphPackages = (device) => treeGraph(device).packages;
