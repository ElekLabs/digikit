// The templates against the real tools: every new module is made by the generator in a copy of the repository (`patchkit gen` rewrites
// committed files), so nothing changes in this one.
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

const SOURCE = fileURLToPath(new URL('../../../../', import.meta.url));
// installed tools and toolchains, linked into the copy and only read
const LINKED = ['.venv', 'out/tools'];
const OUTER = /^(NX_|DIGI_PK_ROOT$|PATCHKIT_)/;

let copy = '';

/** A copy of the working tree: the files git tracks or would track, in a repository of its own (the Nx plugins list files with git). */
function copyTree(to: string): void {
  const listed = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
    cwd: SOURCE,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  const files = listed.split('\0').filter((file) => file && existsSync(join(SOURCE, file)));
  // the node_modules of a workspace package hold relative links only: copied, they name the packages of the copy
  const linksOfPackages = files
    .filter((file) => file.endsWith('/package.json'))
    .map((file) => join(dirname(file), 'node_modules'))
    .filter((dir) => existsSync(join(SOURCE, dir)));
  for (const path of [...files, ...linksOfPackages])
    cpSync(join(SOURCE, path), join(to, path), { recursive: true, verbatimSymlinks: true });
  // node_modules is a folder of the copy's own with a link for each entry, so what a tool writes in it stays in the copy
  mkdirSync(join(to, 'node_modules'));
  const installed = readdirSync(join(SOURCE, 'node_modules')).map((entry) => join('node_modules', entry));
  for (const path of [...LINKED, ...installed]) {
    mkdirSync(dirname(join(to, path)), { recursive: true });
    symlinkSync(join(SOURCE, path), join(to, path));
  }
  execFileSync('git', ['init', '-q'], { cwd: to });
  execFileSync('git', ['add', '-A'], { cwd: to });
}

/** One command in the copy; a failure fails the test with the end of its output. */
function run(command: string, ...args: string[]): void {
  const env: NodeJS.ProcessEnv = {
    // what an outer Nx run or a variable of this repository says is not for the copy
    ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !OUTER.test(name))),
    NX_DAEMON: 'false',
    // the shared cache server knows this repository only
    DIGI_NX_REMOTE: '0',
    // the copy holds this repository's own mise.toml: it is trusted for these commands only, nothing is stored
    MISE_TRUSTED_CONFIG_PATHS: copy,
    // the installed packages are this repository's: pnpm and uv must not install or sync in the copy
    pnpm_config_verify_deps_before_run: 'false',
    UV_NO_SYNC: '1',
  };
  const done = spawnSync(command, args, { cwd: copy, env, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
  if (done.status !== 0)
    throw new Error(`${command} ${args.join(' ')} failed:\n${`${done.stdout}\n${done.stderr}`.slice(-4000)}`);
}

const generate = (...args: string[]) =>
  run('node', 'tools/nx/nx.mjs', 'generate', './tools/generators/module:module', '--interactive=false', ...args);

beforeAll(() => {
  copy = mkdtempSync(join(tmpdir(), 'digi-module-new-'));
  copyTree(copy);
});

afterAll(() => {
  if (copy) rmSync(copy, { recursive: true, force: true });
});

describe('a new module', () => {
  it('a service builds, packs for the three devices and passes its suite', () => {
    generate('service', 'gen_probe');
    for (const device of ['dt2', 'dn2', 'st']) {
      const file = `dist/gen_probe-${device}.dks`;
      const service = ['core/services/gen_probe', '--manifest', 'services/gen_probe/dks/module.toml'];
      run('dist/patchkit/patchkit', '--root', '.', 'pack', ...service, '--device', device, '-o', file);
      expect(existsSync(join(copy, file))).toBe(true);
    }
    run('node', 'tools/nx/nx.mjs', 'run', 'dkrt-svc-gen-probe:rust-tests');
  });

  it.each(['machine', 'fx', 'tool', 'lfo-shape'])('a %s generates and builds', (kind) => {
    generate(kind, `probe/gen_${kind.replace('-', '_')}`);
  });
});
