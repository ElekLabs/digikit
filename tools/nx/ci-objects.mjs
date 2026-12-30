// The one owner of the CI build of the core objects (docs/LAYOUT.md "The objects store"): installs or restores the toolchains, builds
// every core object of `runtime/` and `services/` from source and writes a manifest of their hashes. The workflow only calls this
// script, and `tools/ci/local-objects.sh` runs the same script in a Linux container.
//
//   node tools/nx/ci-objects.mjs [--manifest FILE] [--pack FILE] [--skip-toolchains] [--proof]
//
// --proof runs tools/ci/flash-floor-proof.sh after the build (a pull request or merge group).
//
// Env: DIGI_CI_CACHE   directory holding the restorable state: `tools/` (becomes out/tools: the m68k GCC, the pinned nightly's
//                      codegen-gcc back end and its sources) and `target/` (cargo target of the patchkit binary). Unset: the
//                      repository's own out/tools and dist/cargo, as on a developer's machine.
//      DIGI_CI_MANIFEST  default manifest path (default out/ci-objects/manifest.json)
// Objects are built with `--force`, never taken from the store, so the manifest is the proof of what the sources produce.
// The manifest lists `{ path: sha256 }` for every `build/*.dko.json`, every provenance sidecar `build/*.dko.prov.json` (ignored build output,
// not committed), every names sidecar `build/*.dko.names.json` (the compiler's names of a canonical Rust object) and every origin note
// `build/*.dko.origin.json`.
// --pack FILE writes a tar of the built objects (`build/*.dko.json` with their provenance sidecars, names sidecars and origin notes,
// repository-relative): the pull request's test job unpacks it into its checkout, where the readers of the objects store find an unpublished
// object as "a local build".
// Before the objects are built, the ColdFire V4e ISA check runs on the toolchain image's libgcc (`patchkit dko isa-check`): the image
// build cannot run it (the patchkit binary does not exist there yet, PK_NO_ISACHECK in tools/ci/toolchain.Dockerfile).
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, resolve, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { STORE_TREES } from './store-trees.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

const log = (msg) => console.error(`ci-objects: ${msg}`);
const timed = (label, fn) => {
  const t0 = Date.now();
  const r = fn();
  log(`${label}: ${((Date.now() - t0) / 1000).toFixed(0)} s`);
  return r;
};
const run = (cmd, args, opts = {}) => {
  log(`$ ${cmd} ${args.join(' ')}`);
  const r = spawnSync(cmd, args, { cwd: ROOT, stdio: 'inherit', ...opts });
  if (r.status !== 0) throw new Error(`${cmd} ${args.slice(0, 4).join(' ')} failed (${r.status ?? r.signal})`);
};

/** Makes out/tools a link to `<cache>/tools` (the cache keeps toolchains between runs). */
function linkTools(cache) {
  const target = join(cache, 'tools');
  mkdirSync(target, { recursive: true });
  mkdirSync(join(ROOT, 'out'), { recursive: true });
  const link = join(ROOT, 'out', 'tools');
  if (existsSync(link) || lstatSync(link, { throwIfNoEntry: false })) rmSync(link, { recursive: true, force: true });
  symlinkSync(target, link);
}

const toolchainsReady = () => {
  const r = spawnSync('uv', ['run', 'python', '-m', 'tools.patchkit.pk_toolchains', 'status'], {
    cwd: ROOT,
    encoding: 'utf8',
  });
  if (r.status !== 0) return false;
  const s = JSON.parse(r.stdout);
  return Boolean(s.m68k_elf_gcc && s.libgcc_cf54418 && s.codegen_gcc);
};

function ensureToolchains() {
  if (toolchainsReady()) return log('toolchains restored from the cache');
  for (const t of ['m68k', 'codegen-gcc'])
    timed(`toolchain ${t}`, () => run('uv', ['run', 'python', '-m', 'tools.patchkit.pk_toolchains', t]));
}

const sha256 = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');

function* buildFiles(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) {
      if (e.name === 'node_modules' || e.name === 'target') continue;
      yield* buildFiles(p);
    } else if (/\/build\/[^/]+\.dko(\.prov|\.names|\.origin)?\.json$/.test(p.split('\\').join('/'))) yield p;
  }
}

function manifest() {
  const files = {};
  for (const tree of STORE_TREES)
    for (const p of buildFiles(join(ROOT, tree))) files[relative(ROOT, p).split('\\').join('/')] = sha256(p);
  return Object.fromEntries(Object.entries(files).toSorted(([a], [b]) => (a < b ? -1 : 1)));
}

function main() {
  const args = process.argv.slice(2);
  const opt = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
  const out = resolve(ROOT, opt('--manifest') ?? process.env.DIGI_CI_MANIFEST ?? 'out/ci-objects/manifest.json');
  const cache = process.env.DIGI_CI_CACHE ? resolve(process.env.DIGI_CI_CACHE) : null;
  const t0 = Date.now();
  if (cache) {
    linkTools(cache);
    mkdirSync(join(cache, 'target'), { recursive: true });
  }
  timed('cargo fetch', () => run('cargo', ['fetch', '--locked']));
  if (!args.includes('--skip-toolchains')) timed('toolchains', ensureToolchains);
  const targetDir = cache ? join(cache, 'target') : join(ROOT, 'dist', 'cargo');
  timed('patchkit binary', () =>
    run('cargo', ['build', '-p', 'patchkit', '--release', '--locked', '--target-dir', targetDir]),
  );
  const pk = join(targetDir, 'release', 'patchkit');
  timed('libgcc ISA check', () => {
    const r = spawnSync('uv', ['run', 'python', '-m', 'tools.patchkit.pk_toolchains', 'status'], {
      cwd: ROOT,
      encoding: 'utf8',
    });
    const libgcc = r.status === 0 ? JSON.parse(r.stdout).libgcc_cf54418 : null;
    if (!libgcc) throw new Error('no libgcc-cf54418.a to ISA-check (pk_toolchains status)');
    run(pk, ['dko', 'isa-check', libgcc]);
  });
  timed('objects', () => {
    for (const tree of STORE_TREES)
      run(pk, ['--root', '.', 'build', '--force', '--tree', tree], {
        env: { ...process.env, DIGI_OBJECT_STORE: 'off' },
      });
  });
  const files = manifest();
  mkdirSync(dirname(out), { recursive: true });
  const pack = opt('--pack');
  if (pack) {
    const objects = Object.keys(files).filter(
      (p) =>
        p.endsWith('.dko.json') ||
        p.endsWith('.dko.prov.json') ||
        p.endsWith('.dko.names.json') ||
        p.endsWith('.dko.origin.json'),
    );
    const list = join(dirname(out), 'objects.list');
    writeFileSync(list, `${objects.join('\n')}\n`);
    mkdirSync(dirname(resolve(ROOT, pack)), { recursive: true });
    run('tar', ['-cf', resolve(ROOT, pack), '-T', list]);
    log(`${objects.length} objects packed into ${pack}`);
  }
  // The attestation: the key (`source_sha256`) each core object was built under, in this image, from this very commit. A later job that
  // cannot compute a ColdFire key (no toolchain) takes it when it checks out the same commit (patchkit-object `Store::key_of`).
  const keys = Object.fromEntries(
    Object.keys(files)
      .filter((p) => p.endsWith('.dko.prov.json'))
      .map((p) => [
        p.replace(/\.dko\.prov\.json$/, '.dko.json'),
        JSON.parse(readFileSync(join(ROOT, p), 'utf8')).source_sha256,
      ]),
  );
  const commit = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: ROOT, encoding: 'utf8' }).stdout.trim();
  writeFileSync(out, `${JSON.stringify({ commit, keys, objects: files }, null, 2)}\n`);
  const n = Object.keys(files).filter((p) => p.endsWith('.dko.json')).length;
  log(`${n} objects, manifest ${out} (${((Date.now() - t0) / 1000).toFixed(0)} s)`);
  // last: it rebuilds the runtime's objects (and restores them), so the manifest and the pack are written before it
  if (args.includes('--proof')) {
    timed('patchkit-tools binary', () =>
      run('cargo', ['build', '-p', 'patchkit-tools', '--release', '--locked', '--target-dir', targetDir]),
    );
    timed('flash floor proof', () =>
      run('tools/ci/flash-floor-proof.sh', [], {
        env: {
          ...process.env,
          DIGI_OBJECT_STORE: 'off',
          PATCHKIT: pk,
          PATCHKIT_TOOLS: join(targetDir, 'release', 'patchkit-tools'),
        },
      }),
    );
  }
}

main();
