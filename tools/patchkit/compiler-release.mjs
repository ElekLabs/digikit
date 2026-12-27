#!/usr/bin/env node
// The prebuilt module compiler on GitHub Releases, one release per recipe key (compiler-store.mjs): the pin that names the one this checkout
// downloads, the download into the compiler store, and the publish by CI (.github/workflows/module-compiler.yml). The pin (gcc-wasm.release.json) is
// `{ recipeKey, url, sha256 }`, or `{}` when nothing is pinned. It is no recipe file: it would change the key it names.
//   compiler-release.mjs publish DIST   release the packed toolchain DIST unless its recipe key has a release, and print the pin (Linux, GNU tar)
import { execFileSync } from 'node:child_process';
import { appendFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { carries, RECIPE, recipeKey, sha256 } from './compiler-store.mjs';

const ROOT = fileURLToPath(new URL('../..', import.meta.url));
export const PIN_FILE = 'tools/patchkit/gcc-wasm.release.json';
const TIMEOUT_MS = 10 * 60_000;

export const readPin = (root = ROOT) => JSON.parse(readFileSync(join(root, PIN_FILE), 'utf8'));
export const releaseTag = (key) => `module-compiler-${key.slice(0, 12)}`;
const archiveName = (key) => `${releaseTag(key)}.tar.gz`;

async function httpGet(url, signal) {
  const limits = [AbortSignal.timeout(TIMEOUT_MS), ...(signal ? [signal] : [])];
  const response = await fetch(url, { signal: AbortSignal.any(limits) });
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return Buffer.from(await response.arrayBuffer());
}

const untar = (archive, folder) => execFileSync('tar', ['-xzf', archive, '-C', folder]);

/**
 * Download the pinned toolchain of `key` into the store. False when the pin names none or the download fails (`log` says why); throws, with the
 * store unchanged, when what arrives is not what the pin names.
 */
export async function fetchPrebuilt({
  key,
  pin,
  store,
  signal,
  download = httpGet,
  unpack = untar,
  log = console.log,
}) {
  if (pin.recipeKey !== key) return false;
  log(`downloading the module compiler: ${pin.url}`);
  let bytes;
  try {
    bytes = await download(pin.url, signal);
  } catch (e) {
    log(`the module compiler did not download (${e.cause?.message ?? e.message}): ${pin.url}`);
    return false;
  }
  if (sha256(bytes) !== pin.sha256) throw new Error(`${pin.url}: sha256 differs from ${PIN_FILE}: refused`);
  const temp = mkdtempSync(join(tmpdir(), 'module-compiler-'));
  try {
    const folder = join(temp, 'toolchain');
    mkdirSync(folder);
    writeFileSync(join(temp, 'archive.tar.gz'), bytes);
    unpack(join(temp, 'archive.tar.gz'), folder);
    if (!carries(folder, key)) throw new Error(`${pin.url}: not a whole toolchain of recipe ${key}: refused`);
    store.publish(key, folder);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
  return true;
}

/**
 * Release the toolchain of `key` once. A draft is what an interrupted publish left: it goes, and the release starts again. The release is public only
 * after every asset is up. Says which, and the pin of the release.
 */
export function publishRelease({ key, releases, assets }) {
  const tag = releaseTag(key);
  const found = releases.find(tag);
  const exists = found.some((r) => !r.draft);
  if (!exists) {
    for (const draft of found) releases.remove(draft.id);
    releases.createDraft(tag, assets());
    releases.publish(tag);
  }
  const name = archiveName(key);
  const sum = releases.read(tag, `${name}.sha256`).split(' ')[0];
  return {
    how: exists ? 'exists' : 'published',
    pin: { recipeKey: key, url: releases.url(tag, name), sha256: sum },
  };
}

/** A tar.gz of `files` in `folder` whose bytes depend on their names, contents and execute bits only (GNU tar). */
function packArchive(folder, files, to) {
  const tar = execFileSync(
    'tar',
    [
      '--sort=name',
      '--format=ustar',
      '--mtime=@0',
      '--owner=0',
      '--group=0',
      '--numeric-owner',
      '--mode=u=rwX,go=rX',
      '-cf',
      '-',
      '-C',
      folder,
      ...files,
    ],
    { maxBuffer: 1 << 30 },
  );
  writeFileSync(to, gzipSync(tar, { level: 9 }));
}

/** The sources linked into the tools, as the GPL asks: url -> sha256, from the pins of the builds. */
function sourcePins() {
  const gnu = execFileSync(
    'python3',
    [
      '-c',
      'import json; from tools.patchkit import pk_toolchains as p; ' +
        'print(json.dumps({u: p.SHA256[u.rsplit("/", 1)[1]] for u in (p.GCC[1], p.BINUTILS[1])}))',
    ],
    { cwd: ROOT, encoding: 'utf8' },
  );
  const { urlBase, files } = JSON.parse(
    readFileSync(join(ROOT, 'tools/patchkit/gcc-wasm.lock.json'), 'utf8'),
  ).prerequisites;
  const libs = Object.entries(files).map(([file, sum]) => [`${urlBase}/${file}`, sum]);
  return [...Object.entries(JSON.parse(gnu)), ...libs];
}

/** Every file of the release, written into `folder`; the sources are fetched and checked here. */
function releaseAssets(key, dist, folder) {
  const archive = join(folder, archiveName(key));
  packArchive(dist, ['.'], archive);
  writeFileSync(`${archive}.sha256`, `${sha256(readFileSync(archive))}  ${basename(archive)}\n`);
  const scripts = join(folder, 'build-scripts.tar.gz');
  const recipe = [...RECIPE, 'compiler-store.mjs', 'compiler-release.mjs', 'process-claim.mjs'].map(
    (f) => `tools/patchkit/${f}`,
  );
  packArchive(ROOT, recipe, scripts);
  const sources = [];
  for (const [url, sum] of sourcePins()) {
    const file = join(folder, basename(url));
    // curl resumes and retries: ftp.gnu.org can take long, and the job's timeout bounds it
    execFileSync('curl', ['-fsSL', '--retry', '5', '-o', file, url], { stdio: 'inherit' });
    if (sha256(readFileSync(file)) !== sum) throw new Error(`${url}: sha256 differs from its pin`);
    sources.push(file);
  }
  return [archive, `${archive}.sha256`, scripts, ...sources];
}

const NOTES = `This is a build tool of digikit, not a digikit version: the WebAssembly compiler for modules (GCC and GNU binutils for m68k-elf, built
for wasm32-wasip1). A checkout downloads it by the pin in ${PIN_FILE}.

GCC, binutils, GMP, MPFR and MPC are free software under the GNU GPL and LGPL. Their exact sources are attached, with the scripts that build them
(build-scripts.tar.gz).`;

/** The releases of the repository, through `gh`. */
function githubReleases(repo, commit) {
  const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8' });
  return {
    find: (tag) =>
      gh(
        'api',
        '--paginate',
        `repos/${repo}/releases`,
        '--jq',
        `.[] | select(.tag_name == "${tag}") | [.id, .draft] | @tsv`,
      )
        .split('\n')
        .filter(Boolean)
        .map((line) => line.split('\t'))
        .map(([id, draft]) => ({ id, draft: draft === 'true' })),
    remove: (id) => gh('api', '-X', 'DELETE', `repos/${repo}/releases/${id}`),
    createDraft: (tag, files) =>
      gh(
        'release',
        'create',
        tag,
        ...files,
        '-R',
        repo,
        '--draft',
        '--prerelease',
        '--latest=false',
        '--target',
        commit,
        '--title',
        `Module compiler ${tag.slice(-12)} (build tool, not a digikit version)`,
        '--notes',
        NOTES,
      ),
    publish: (tag) => gh('release', 'edit', tag, '-R', repo, '--draft=false', '--latest=false'),
    read: (tag, name) => gh('release', 'download', tag, '-R', repo, '--pattern', name, '--output', '-'),
    url: (tag, name) => `https://github.com/${repo}/releases/download/${tag}/${name}`,
  };
}

async function main([command, dist]) {
  // RELEASE_COMMIT: the built commit, where the workflow does not run on it (GITHUB_SHA cannot be set)
  const { GITHUB_REPOSITORY: repo, GITHUB_STEP_SUMMARY: summary } = process.env;
  const commit = process.env.RELEASE_COMMIT ?? process.env.GITHUB_SHA;
  if (command !== 'publish' || !dist || !repo || !commit)
    throw new Error('usage: compiler-release.mjs publish DIST (in GitHub Actions)');
  const key = recipeKey();
  if (!carries(resolve(dist), key)) throw new Error(`${dist} is not a whole toolchain of recipe ${key}`);
  const releases = githubReleases(repo, commit);
  const temp = mkdtempSync(join(tmpdir(), 'module-compiler-release-'));
  try {
    const exists = releases.find(releaseTag(key)).some((r) => !r.draft);
    const files = exists ? [] : releaseAssets(key, resolve(dist), temp);
    const { how, pin } = publishRelease({ key, releases, assets: () => files });
    const text = JSON.stringify(pin, null, 2);
    console.log(`compiler-release: ${how} ${releaseTag(key)}; the content of ${PIN_FILE}:\n${text}`);
    if (summary) appendFileSync(summary, `${how} ${releaseTag(key)}. ${PIN_FILE}:\n\n\`\`\`json\n${text}\n\`\`\`\n`);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2)).catch((e) => {
    console.error(`compiler-release: ${e.message}`);
    process.exit(1);
  });
}
