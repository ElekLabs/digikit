// The cache key of the daemon and of the core library: the hashes of a fixed input set are the store keys of built binaries, so a change of the record
// format is a rekey of every cached daemon and core (key stability), and the audit must still catch a file or a crate the key leaves out.
import { mkdirSync, mkdtempSync, realpathSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  audit,
  buildKeyOf,
  crateListProblemsOf,
  engineAudit,
  guestKeyOf,
  isNotBuildInput,
  keyOf,
  parseDepfile,
  repoFiles,
  SOURCE_GLOBS,
} from '../emud-key.mjs';

// the recipe files come from a lister, never from git
const listed = (_root, globs) =>
  ['tools/emulator/digi_env.py', 'tools/devtools/pgo/train.mjs'].filter((n) => globs.includes(n));
const buildKey = (inputs, root) => buildKeyOf(inputs, root, '', listed);
const write = (path, text) => {
  mkdirSync(join(path, '..'), { recursive: true });
  writeFileSync(path, text);
};
const fixture = () => {
  const dir = mkdtempSync(join(realpathSync(tmpdir()), 'emud-key-'));
  for (const [name, text] of [
    ['src/a.rs', 'a'],
    ['src/b.rs', 'b'],
    ['gen/x.rs', 'x'],
    ['p.profdata', 'prof'],
  ])
    write(join(dir, name), text);
  const inputs = {
    files: { 'a.rs': join(dir, 'src/a.rs'), 'b.rs': join(dir, 'src/b.rs') },
    gen: { gen: join(dir, 'gen') },
    profdata: join(dir, 'p.profdata'),
    rustc: 'rustc 1',
    flags: { features: 'sharc,play', ü: 'é' },
  };
  return { dir, inputs };
};

describe('key', () => {
  it('keeps the hash of a fixed input set (the store key of cached builds)', () => {
    expect(keyOf(fixture().inputs)).toBe('c492755a9b4b8b553452de72ee857562f3a47f04ea97f2a511bfa20a55f2eb01');
  });

  it('follows every input and ignores the order of the files', () => {
    const { dir, inputs } = fixture();
    const base = keyOf(inputs);
    expect(keyOf({ ...inputs, files: { 'b.rs': inputs.files['b.rs'], 'a.rs': inputs.files['a.rs'] } })).toBe(base);
    write(join(dir, 'src/a.rs'), 'a2');
    expect(keyOf(inputs)).not.toBe(base);
    write(join(dir, 'src/a.rs'), 'a');
    write(join(dir, 'gen/x.rs'), 'x2');
    expect(keyOf(inputs)).not.toBe(base);
    write(join(dir, 'gen/x.rs'), 'x');
    write(join(dir, 'p.profdata'), 'prof2');
    expect(keyOf(inputs)).not.toBe(base);
    write(join(dir, 'p.profdata'), 'prof');
    expect(keyOf({ ...inputs, flags: { features: 'other' } })).not.toBe(base);
    expect(keyOf({ ...inputs, rustc: 'rustc 2' })).not.toBe(base);
    expect(keyOf({ ...inputs, profdata: null })).not.toBe(base);
  });
});

describe('guest key', () => {
  const versions = { SCHEMA_VERSION: 1, SNAPSHOT_FORMAT: 2 };
  const device = (dir, stem, short, extra = '') =>
    write(join(dir, 'devices', `${stem}.toml`), `[device]\nshort = "${short}"\n${extra}`);
  const cell = (ready) => `[acceptance]\nfirmware = "1.0"\nready_dir = "${ready}"\n`;
  const key = (dir, names, keep) =>
    guestKeyOf({ gen: {}, profdata: null, rustc: 'r', flags: {} }, names, 'c 1.0', {
      root: dir,
      keep,
      versions,
      list: listed,
    });

  it('keeps the hash of a fixed input set', () => {
    const { dir } = fixture();
    write(join(dir, 'a.rs'), 'a');
    expect(key(dir, ['a.rs'], null)).toBe('0aef847c460cf6f30a6da003a6876540db516969b9c9b57d9c10c3e04c080e8d');
  });

  it('ignores the PGO profile and its flags only', () => {
    const { dir } = fixture();
    write(join(dir, 'a.rs'), 'a');
    write(join(dir, 'tools/emulator/digi_env.py'), 'env 1');
    write(join(dir, 'tools/devtools/pgo/train.mjs'), 'train 1');
    const flags = (rustflags) => ({ rustflags, CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: 'false' });
    const inputs = {
      gen: {},
      profdata: join(dir, 'p.profdata'),
      rustc: 'r',
      flags: flags('-Cprofile-use=/x/p.profdata -Ctarget-feature=+a'),
    };
    const guest = (i) => guestKeyOf(i, ['a.rs'], 'c 1.0', { root: dir, keep: null, versions, list: listed });
    const base = guest(inputs);
    write(join(dir, 'p.profdata'), 'other profile');
    expect(guest({ ...inputs, flags: flags('-Cprofile-use=<profdata sha256 q q> -Ctarget-feature=+a') })).toBe(base);
    expect(guest({ ...inputs, profdata: null, flags: flags('-Ctarget-feature=+a') })).toBe(base);
    expect(guest({ ...inputs, rustc: 'r2' })).not.toBe(base);
    expect(guest({ ...inputs, flags: flags('-Cprofile-use=/x/p.profdata -Ctarget-feature=+b') })).not.toBe(base);
    expect(guest({ ...inputs, flags: { ...inputs.flags, CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS: 'true' } })).not.toBe(
      base,
    );
    write(join(dir, 'tools/devtools/pgo/train.mjs'), 'train 2');
    expect(guest(inputs)).toBe(base);
    write(join(dir, 'tools/emulator/digi_env.py'), 'env 2');
    expect(guest(inputs)).not.toBe(base);
    const build = buildKey(inputs, dir);
    expect(buildKey({ ...inputs, flags: flags('-Cprofile-use=/y/q.profdata -Ctarget-feature=+a') }, dir)).not.toBe(
      build,
    );
    expect(buildKey({ ...inputs, profdata: null }, dir)).not.toBe(build);
  });

  it('ignores the files of every other device, and of a device without a cell', () => {
    const { dir } = fixture();
    device(dir, 'one', 'c1', cell('x'));
    device(dir, 'two', 'c2', cell('x'));
    device(dir, 'none', 'n1');
    const names = ['devices/one.toml', 'devices/two.toml', 'devices/none.toml'];
    const base = { c1: key(dir, names, 'c1'), c2: key(dir, names, 'c2') };
    device(dir, 'two', 'c2', cell('y'));
    device(dir, 'none', 'n1', '# edit\n');
    expect(key(dir, names, 'c1')).toBe(base.c1);
    expect(key(dir, names, 'c2')).not.toBe(base.c2);
  });

  it('moves with a port folder of its device only, and ignores test sources', () => {
    const { dir } = fixture();
    device(dir, 'one', 'c1', cell('x'));
    device(dir, 'two', 'c2', cell('x'));
    for (const n of ['src/lib.rs', 'src/tests.rs', 'ports/c1-1.0/port.toml', 'ports/c2-1.0/port.toml'])
      write(join(dir, n), '1');
    const names = [
      'devices/one.toml',
      'devices/two.toml',
      'src/lib.rs',
      'src/tests.rs',
      'ports/c1-1.0/port.toml',
      'ports/c2-1.0/port.toml',
    ];
    const base = { c1: key(dir, names, 'c1'), c2: key(dir, names, 'c2') };
    write(join(dir, 'src/tests.rs'), '2');
    write(join(dir, 'ports/c2-1.0/port.toml'), '2');
    expect(key(dir, names, 'c1')).toBe(base.c1);
    expect(key(dir, names, 'c2')).not.toBe(base.c2);
    write(join(dir, 'src/lib.rs'), '2');
    expect(key(dir, names, 'c1')).not.toBe(base.c1);
  });

  it('reports a control file in the engine dependency file', () => {
    const control = 'packages/emulator/control/src/dispatch.rs';
    expect(engineAudit(['packages/emulator/periph/src/lib.rs', control])).toEqual([control]);
  });
});

describe('audit', () => {
  it('parses escapes and continuations of a dependency file', () => {
    expect(parseDepfile('/t/digi-emud: /r/a.rs /r/with\\ space.rs \\\n  /r/b.rs\n')).toEqual([
      '/r/a.rs',
      '/r/with space.rs',
      '/r/b.rs',
    ]);
  });

  it('drops the Windows verbatim prefix of a dependency', () => {
    expect(parseDepfile('t: \\\\?\\C:\\r\\a.rs /r/b.rs\n')).toEqual(['C:\\r\\a.rs', '/r/b.rs']);
  });

  it('flags a file the key does not cover, accepts build output, and checks a directory dependency', () => {
    const { dir, inputs } = fixture();
    const target = join(dir, 'target');
    write(join(target, 'build/gen.rs'), 'o');
    write(join(dir, 'stray.txt'), 's');
    const covered = `${dir}/src/a.rs ${dir}/gen/x.rs ${dir}/p.profdata ${target}/build/gen.rs`;
    expect(audit(inputs, `${target}/digi-emud: ${covered} ${dir}/stray.txt\n`, target, dir)).toEqual([
      `${dir}/stray.txt`,
    ]);
    expect(audit(inputs, `${target}/digi-emud: ${covered}\n`, target, dir)).toEqual([]);
    write(join(dir, 'src/extra.rs'), 'e');
    expect(audit(inputs, `${target}/digi-emud: ${dir}/src\n`, target, dir)).toEqual([join(dir, 'src/extra.rs')]);
  });

  it('accepts the files the key leaves out (tests, Markdown, project files) and still flags a real stray', () => {
    const { dir, inputs } = fixture();
    const leftOut = [
      'packages/x/src/store/tests.rs',
      'packages/x/src/store_tests.rs',
      'packages/x/README.md',
      'packages/x/project.json',
    ];
    for (const n of [...leftOut, 'packages/x/src/real.rs']) write(join(dir, n), 't');
    const dep = [...leftOut, 'packages/x/src/real.rs'].map((n) => join(dir, n)).join(' ');
    expect(audit(inputs, `${dir}/target/digi-emud: ${dep}\n`, join(dir, 'target'), dir)).toEqual([
      join(dir, 'packages/x/src/real.rs'),
    ]);
  });
});

describe('crate list', () => {
  const root = mkdtempSync(join(tmpdir(), 'emud-crates-'));
  for (const c of ['packages/dkprof', 'packages/unused']) write(join(root, c, 'Cargo.toml'), '');
  it('fails when a crate of the daemon is not named, or a named crate is not linked', () => {
    const globs = SOURCE_GLOBS.filter((g) => g !== 'packages/dkprof/**');
    expect(
      crateListProblemsOf(['packages/dkprof', 'packages/emulator/engine', 'runtime/core/fit'], globs, root),
    ).toEqual(['packages/dkprof: a crate of the daemon that SOURCE_GLOBS does not name']);
    expect(
      crateListProblemsOf(['packages/emulator/engine'], ['packages/unused/**', 'packages/emulator/**'], root),
    ).toEqual(['packages/unused: named by SOURCE_GLOBS, but the daemon does not link it']);
  });
});

describe('file filter', () => {
  it('leaves out Markdown, project files, provenance and the unit-test sources below a project root', () => {
    for (const n of [
      'docs/a.md',
      'packages/x/project.json',
      'services/s/surface.toml',
      'modules/m/a.dko.prov.json',
      'packages/x/src/store/tests.rs',
      'packages/x/tests/it.rs',
    ])
      expect(isNotBuildInput(n), n).toBe(true);
    // the top-level tests/ holds fixtures that builds read
    for (const n of ['packages/x/src/lib.rs', 'tests/scenarios/a.json', 'tools/nx/emud-key.mjs'])
      expect(isNotBuildInput(n), n).toBe(false);
  });

  it('keeps the files of the lister that exist, sorted and unique, and drops directories and filtered files', () => {
    const dir = mkdtempSync(join(realpathSync(tmpdir()), 'emud-repo-'));
    for (const n of ['b.rs', 'a.rs', 'README.md', 'packages/x/tests/t.rs']) write(join(dir, n), '1');
    const list = () => ['b.rs', 'a.rs', 'a.rs', 'gone.rs', 'packages', 'README.md', 'packages/x/tests/t.rs', ''];
    expect(repoFiles(dir, ['*'], list)).toEqual(['a.rs', 'b.rs']);
  });
});
