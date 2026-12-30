// The templates against the real tools: a module of every kind, made by the generator in a copy of the repository (`patchkit gen`
// rewrites committed files), so nothing changes in this one. The generate and build commands are the ones of `module:new`
// (module-command.ts), run in the copy, where they compile patchkit once. The service's build is an Nx target, too slow to run in a
// copy: the target it names must exist, and patchkit builds, packs and checks the service (the binaries of patchkit:cli and
// patchkit-tools:cli of this repository, run over the copy).
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { flushChanges, FsTree } from 'nx/src/generators/tree.js';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import moduleGenerator from '../generator.ts';
import { moduleCommand } from '../module-command.ts';
import type { ModuleKind } from '../module-kind.ts';
import { moduleFolder } from '../module-folder.ts';
import { type NewModule, stepsOf } from '../new-module.ts';
import { templateValues } from '../template-values.ts';

const SOURCE = fileURLToPath(new URL('../../../../', import.meta.url));
const PATCHKIT = join(SOURCE, 'dist/patchkit/patchkit');
const PATCHKIT_TOOLS = join(SOURCE, 'dist/patchkit-tools/patchkit-tools');
const RUST = /^rust\s*=\s*"([^"]+)"/m.exec(readFileSync(join(SOURCE, 'mise.toml'), 'utf8'))?.[1] ?? 'stable';

const CONTENT: ModuleKind[] = ['machine', 'fx', 'tool', 'lfo-shape'];
const contentName = (kind: ModuleKind) => `gen_${kind.replace('-', '_')}`;

let copy = '';

/** A copy of the working tree (the files git tracks or would track) with the installed toolchains linked into it. */
function copyTree(to: string): void {
  const listed = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
    cwd: SOURCE,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  for (const file of listed.split('\0'))
    if (file && existsSync(join(SOURCE, file)))
      cpSync(join(SOURCE, file), join(to, file), { recursive: true, verbatimSymlinks: true });
  mkdirSync(join(to, 'out'), { recursive: true });
  symlinkSync(join(SOURCE, 'out/tools'), join(to, 'out/tools'));
  // the installed packages, of the root and of each workspace package
  for (const file of listed.split('\0')) {
    if (basename(file) !== 'package.json') continue;
    const packages = join(dirname(file), 'node_modules');
    if (existsSync(join(SOURCE, packages)) && existsSync(join(to, file)) && !existsSync(join(to, packages)))
      symlinkSync(join(SOURCE, packages), join(to, packages));
  }
  // the nx plugins read the tracked files from git
  for (const args of [
    ['init', '-q'],
    ['add', '-A'],
  ])
    execFileSync('git', args, { cwd: to, env: ownGit() });
}

/** The environment without what names another repository to git (a hook sets it). */
const ownGit = (): NodeJS.ProcessEnv =>
  Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_')));

/** One command in the copy; its output, and a failure fails the test with the end of it. */
function runWith(extra: Record<string, string>, command: string, args: string[]): string {
  const env: NodeJS.ProcessEnv = {
    ...ownGit(),
    // the copy holds this repository's own mise.toml: it is trusted for these commands only, nothing is stored
    MISE_TRUSTED_CONFIG_PATHS: copy,
    // `uv run` in the copy uses this repository's environment as it is
    UV_PROJECT_ENVIRONMENT: process.env['UV_PROJECT_ENVIRONMENT'] ?? join(SOURCE, '.venv'),
    UV_NO_SYNC: '1',
  };
  // what points a tool at this repository instead of the copy
  delete env['DIGI_PK_ROOT'];
  delete env['PATCHKIT_MODULES'];
  Object.assign(env, extra);
  const done = spawnSync(command, args, { cwd: copy, env, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
  if (done.status !== 0)
    throw new Error(`${command} ${args.join(' ')} failed:\n${`${done.stdout}\n${done.stderr}`.slice(-4000)}`);
  return done.stdout;
}

const run = (command: string, ...args: string[]) => runWith({}, command, args);

const patchkit = (...args: string[]) => run(PATCHKIT, '--root', copy, ...args);

/** The new module of `kind` as `module:new` knows it. */
const newModule = (kind: ModuleKind, id: string): NewModule => ({
  kind,
  id,
  folder: moduleFolder(copy, kind, templateValues(kind, id)),
  build: true,
});

/** Runs one step of the new module with the command of `module:new`. */
function perform(module: NewModule, step: 'generate' | 'build'): void {
  const { command, args, env } = moduleCommand(module, step);
  runWith(env ?? {}, command, args);
}

/** The files of a new module in the copy, as the generator writes them; what `module:new` runs afterwards is not run. */
function write(kind: ModuleKind, id: string): void {
  const tree = new FsTree(copy, false);
  moduleGenerator(tree, { kind, id });
  flushChanges(copy, tree.listChanges());
}

beforeAll(() => {
  for (const binary of [PATCHKIT, PATCHKIT_TOOLS])
    if (!existsSync(binary)) throw new Error(`${dirname(binary)} is not built: pnpm nx:pilot run patchkit-tools:cli`);
  copy = mkdtempSync(join(tmpdir(), 'digi-module-new-'));
  copyTree(copy);
  mkdirSync(join(copy, 'dist'));
  write('service', 'gen_probe');
  for (const kind of CONTENT) write(kind, `probe/${contentName(kind)}`);
  // the service's generation is of the whole repository: the registries of all five
  perform(newModule('service', 'gen_probe'), 'generate');
});

afterAll(() => {
  if (copy) rmSync(copy, { recursive: true, force: true });
});

describe('a new service', () => {
  it('is built by an Nx target that exists', () => {
    const module = newModule('service', 'gen_probe');
    expect(stepsOf(module)).toContain('build');
    const [project = '', target = ''] = (moduleCommand(module, 'build').args.at(-1) ?? '').split(':');
    // nx itself: tools/nx/nx.mjs would install packages in the copy first
    const shown = runWith({ NX_DAEMON: 'false' }, 'node_modules/.bin/nx', ['show', 'project', project, '--json']);
    expect(Object.keys((JSON.parse(shown) as { targets: Record<string, unknown> }).targets)).toContain(target);
  });

  it('builds and packs for the three devices', () => {
    patchkit('build', 'services/gen_probe/dks');
    const service = ['core/services/gen_probe', '--manifest', 'services/gen_probe/dks/module.toml'];
    for (const device of ['dt2', 'dn2', 'st']) {
      const file = join(copy, `dist/gen_probe-${device}.dks`);
      patchkit('pack', ...service, '--device', device, '-o', file);
      expect(existsSync(file)).toBe(true);
    }
  });

  it('passes the service check', () => {
    run(PATCHKIT_TOOLS, '--root', copy, 'service-check', 'services/gen_probe');
  });

  it('passes its suite, and the generated registries compile with it', () => {
    const cargo = ['run', RUST, 'cargo'];
    const where = ['--release', '--offline', '--target-dir', 'dist/cargo-tests'];
    run('rustup', ...cargo, 'nextest', 'run', '-p', 'dkrt-svc-gen-probe', ...where);
    run('rustup', ...cargo, 'check', '-p', 'dk-service-rules', ...where);
    // a workspace of its own
    run('rustup', ...cargo, 'check', '--manifest-path', 'packages/service-declarations/Cargo.toml', ...where);
  });
});

describe('a new content module', () => {
  it.each(CONTENT)('of the kind %s is generated and built', (kind) => {
    const module = newModule(kind, `probe/${contentName(kind)}`);
    for (const step of stepsOf(module)) perform(module, step);
  });
});
