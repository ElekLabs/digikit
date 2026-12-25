// The templates against the real tools: a module of every kind, made by the generator in a copy of the repository (`patchkit gen`
// rewrites committed files), is generated, built and checked by patchkit, so nothing changes in this one. patchkit and patchkit-tools
// are the binaries this repository built (dist/, targets patchkit:cli and patchkit-tools:cli), run over the copy: they are the ones
// that a developer's first `patchkit gen` of a new service runs, and no patchkit is compiled here.
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { flushChanges, FsTree } from 'nx/src/generators/tree.js';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import moduleGenerator from '../generator.ts';
import type { ModuleKind } from '../module-kind.ts';

const SOURCE = fileURLToPath(new URL('../../../../', import.meta.url));
const PATCHKIT = join(SOURCE, 'dist/patchkit/patchkit');
const PATCHKIT_TOOLS = join(SOURCE, 'dist/patchkit-tools/patchkit-tools');
const RUST = /^rust\s*=\s*"([^"]+)"/m.exec(readFileSync(join(SOURCE, 'mise.toml'), 'utf8'))?.[1] ?? 'stable';

const CONTENT: ModuleKind[] = ['machine', 'fx', 'tool', 'lfo-shape'];
const contentName = (kind: ModuleKind) => `gen_${kind.replace('-', '_')}`;
const contentDir = (kind: ModuleKind) => `modules/${kind}/probe/${contentName(kind)}`;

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
}

/** One command in the copy; a failure fails the test with the end of its output. */
function run(command: string, ...args: string[]): void {
  const env: NodeJS.ProcessEnv = {
    ...process.env,
    // the copy holds this repository's own mise.toml: it is trusted for these commands only, nothing is stored
    MISE_TRUSTED_CONFIG_PATHS: copy,
  };
  // what points a tool at this repository instead of the copy
  delete env['DIGI_PK_ROOT'];
  delete env['PATCHKIT_MODULES'];
  const done = spawnSync(command, args, { cwd: copy, env, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
  if (done.status !== 0)
    throw new Error(`${command} ${args.join(' ')} failed:\n${`${done.stdout}\n${done.stderr}`.slice(-4000)}`);
}

const patchkit = (...args: string[]) => run(PATCHKIT, '--root', copy, ...args);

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
  // one generation for all five
  patchkit('gen');
});

afterAll(() => {
  if (copy) rmSync(copy, { recursive: true, force: true });
});

describe('a new service', () => {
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
  it.each(CONTENT)('of the kind %s builds', (kind) => {
    patchkit('build', contentDir(kind));
  });
});
