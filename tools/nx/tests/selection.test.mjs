// Selector rules of the merge gate over fixture file lists (docs/TESTING.md "Runtime areas", "Nx gate"): the platform area map, the users of
// a changed port declaration and the rule for a hand-edited device file.
import { describe, expect, it } from 'vitest';
import { deviceShorts } from '../device-files.mjs';
import { groupImporters, harnessGroupOf, ownedConformance, ownershipSelection } from '../device-owners.mjs';
import { changedObjectPaths, gateContext, GateStop } from '../gate-context.mjs';
import { changedObjects, objectChangeMessage } from '../object-state.mjs';
import { portEntryUsers } from '../port-entries.mjs';
import { checkComplete, classify, loadAreas, portAreaSelection } from '../runtime-areas.mjs';
import {
  changedFiles,
  DEVICE_CHECK_BASIC,
  excludingDependencies,
  groupDeviceCheck,
  invocations,
  taskListProblems,
  prebuildPairs,
  withBasicDeviceRuns,
  reachedBasicDeviceRuns,
  reachedTests,
  selectedPairs,
} from '../test-subset.mjs';
import { reasonFiles } from '../explain.mjs';

const areas = loadAreas();
const [DEV] = deviceShorts();

describe('platform areas', () => {
  it('fails a file of a platform module that has no area', () => {
    const bare = { ...areas, areas: { ...areas.areas } };
    delete bare.areas['platform-lfo-table'];
    expect(
      checkComplete(['runtime/platform/lfo-table/src/cf/table.c', 'runtime/platform/input/module.toml'], bare),
    ).toEqual(['runtime/platform/lfo-table/src/cf/table.c']);
  });

  it('keeps the host crate of ui and unit-test sources host-proven', () => {
    expect(classify('runtime/platform/ui/host/src/lib.rs', areas)).toEqual({ kind: 'host-proven' });
    expect(classify('runtime/platform/new-module/tests/x.c', areas)).toEqual({ kind: 'host-proven' });
  });

  it('treats a hostProven file as host-proven outside the scope too', () => {
    expect(classify('services/shortcuts/README.md', { ...areas, hostProven: ['services/**/*.md'] })).toEqual({
      kind: 'host-proven',
    });
    expect(classify('services/shortcuts/dks/src/lib.rs', { ...areas, hostProven: ['services/**/lib.rs'] })).toEqual({
      kind: 'host-proven',
    });
  });

  it('classifies the runtime version file as an area, not host-proven', () => {
    expect(classify('runtime/core/abi/src/version.rs', areas)).toEqual({ kind: 'area', areas: ['resident'] });
  });

  it('lets an area glob win over hostProven', () => {
    const both = { ...areas, hostProven: ['runtime/platform/input/**'] };
    expect(classify('runtime/platform/input/module.toml', both)).toEqual({ kind: 'area', areas: ['platform-input'] });
  });

  it('keeps an object sidecar with ownership, not host-proven', () => {
    expect(classify('runtime/core/build/runtime.dko.prov.json', areas)).toBeUndefined();
  });

  it('does not treat project.json or Markdown outside the runtime as host-proven', () => {
    expect(classify('apps/web/project.json', areas)).toBeUndefined();
    expect(classify('docs/TESTING.md', areas)).toBeUndefined();
  });

  it('leaves a path outside the runtime scope to ownership', () => {
    expect(classify('services/shortcuts/dks/src/lib.rs', areas)).toBeUndefined();
  });
});

const GENERATED = (hook, extra = '') => `
[port]
device = "${DEV}"
version = "1.17"
${extra}
[[anchor]]
name = "cf.draw.fn.rect"
addr = 1
[[hook]]
name = "cf.input.hook.key_event"
mode = "${hook}"
`;
const USES = {
  'cf.draw.fn.rect': { users: ['core/ui'], wide: false },
  'cf.input.hook.key_event': { users: ['core/input'], wide: false },
};
const lookup = (name) => USES[name];

describe('users of a changed generated port file', () => {
  it('selects the users of the entries that differ', () => {
    const got = portEntryUsers({ head: GENERATED('before'), base: GENERATED('replace'), lookup });
    expect(got).toEqual({ users: ['core/input'], wide: false });
  });

  it('sees a change nested inside an entry', () => {
    const nested = (v) =>
      `[port]\ndevice = "${DEV}"\n[[hook]]\nname = "cf.input.hook.key_event"\n[hook.args]\nreg = { a = 1, b = ${v} }\n`;
    const got = portEntryUsers({ head: nested(2), base: nested(1), lookup });
    expect(got).toEqual({ users: ['core/input'], wide: false });
  });

  it('is wide when the header or a limit changes', () => {
    const got = portEntryUsers({
      head: GENERATED('before', 'sha = "b"'),
      base: GENERATED('before', 'sha = "a"'),
      lookup,
    });
    expect(got.wide).toBe(true);
  });

  it('is wide for an entry nothing names, and for one the index does not know', () => {
    const base = GENERATED('before').replace('cf.draw.fn.rect', 'cf.x');
    expect(portEntryUsers({ head: GENERATED('before'), base, lookup }).wide).toBe(true);
    const unsourced = (n) => (n === 'cf.x' ? { users: [], wide: true } : USES[n]);
    expect(portEntryUsers({ head: GENERATED('before'), base, lookup: unsourced }).wide).toBe(true);
  });

  it('is wide for an entry with no users, one only a file no project owns names', () => {
    const only = () => ({ users: [], wide: true });
    expect(portEntryUsers({ head: GENERATED('before'), base: GENERATED('replace'), lookup: only }).wide).toBe(true);
  });

  it('is wide for a changed region nothing names', () => {
    const region = (end) => `[[region]]\nname = "cf.expansion"\nend = ${end}\n`;
    expect(portEntryUsers({ head: region(2), base: region(1), lookup }).wide).toBe(true);
    const used = () => ({ users: ['core/rows'], wide: false });
    expect(portEntryUsers({ head: region(2), base: region(1), lookup: used })).toEqual({
      users: ['core/rows'],
      wide: false,
    });
  });
});

const project = (name, root, files) => ({
  name,
  root,
  modulesUnderTest: [],
  targets: files.map((f) => `test-device--${f}--${DEV}`),
  metadata: { runtimeAcceptance: [{ files: files.map((f) => `${f}.device.test.ts`) }] },
});
const projects = [
  project('core/input', 'runtime/platform/input', ['input-adapter']),
  project('core/ui', 'runtime/platform/ui', ['ui']),
];
const select = (changed, hooks) =>
  ownershipSelection(projects, {
    changed,
    portEntries: (f) => (f.startsWith(`ports/${DEV}-`) ? hooks : undefined),
    deviceOf: (f) => (f === `devices/${DEV}.toml` || f.startsWith(`ports/${DEV}-`) ? DEV : undefined),
  });

describe('port bindings and device files', () => {
  it('selects the tests of the users of a changed generated entry, no device', () => {
    const got = select([`ports/${DEV}-1.0.toml`], { users: ['core/input'], wide: false });
    expect(got.tests.map((t) => t.project)).toEqual(['core/input']);
    expect(got.devices).toEqual([]);
  });

  it('keeps every device run of the device for a wide change of a port file', () => {
    const got = select([`ports/${DEV}-1.0.toml`], { users: [], wide: true });
    expect(got.tests).toEqual([]);
    expect(got.devices).toEqual([DEV]);
  });

  it('keeps every device run of the device for a hand-edited device file', () => {
    const got = select([`devices/${DEV}.toml`], undefined);
    expect(got.devices).toEqual([DEV]);
  });
});

describe('a record reached by a change', () => {
  const bare = { ...project('bare', 'tests/bare', ['bare']), targets: [] };
  const withLeaves = project('leafy', 'tests/leafy', ['leafy']);

  it('throws when the record has no device leaf targets', () => {
    expect(() => ownershipSelection([bare], { changed: ['tests/bare/bare.device.test.ts'] })).toThrow(
      /bare: runtimeAcceptance record for bare\.device\.test\.ts has no device leaf targets/,
    );
  });

  it('selects the full-tier device runs of an edited full-tier-only record, and skips it for a change of its module under test', () => {
    const full = {
      ...project('full', 'tests/full', ['full']),
      targets: ['test-device-full', `test-device-full--${DEV}`],
      modulesUnderTest: ['tests/other'],
    };
    const file = 'tests/full/full.device.test.ts';
    const got = ownershipSelection([full], { changed: [file] });
    expect(got.tests.map((t) => [t.project, t.targets])).toEqual([['full', [`test-device-full--${DEV}`]]]);
    expect(got.covered).toContain(file);
  });

  it('in a two-file record, an edit of the merge-tier file does not select the full-tier-only sibling', () => {
    const two = {
      name: 'two',
      root: 'tests/two',
      modulesUnderTest: [],
      targets: [`test-device--a--${DEV}`, `test-device-full--b--${DEV}`],
      metadata: { runtimeAcceptance: [{ files: ['a.device.test.ts', 'b.device.test.ts'] }] },
    };
    const only = (changed, extra = {}) =>
      ownershipSelection([two], { changed, ...extra }).tests.map((t) => [t.file, t.targets]);
    const a = ['a.device.test.ts', [`test-device--a--${DEV}`]];
    const b = ['b.device.test.ts', [`test-device-full--b--${DEV}`]];
    expect(only(['tests/two/a.device.test.ts'])).toEqual([a]);
    expect(only(['tests/two/b.device.test.ts'])).toEqual([b]);
    // a helper only a imports selects a alone
    const importsOf = (ids) => new Set(ids.some((id) => id.includes('--a--')) ? ['tests/two/helper.ts'] : []);
    expect(only(['tests/two/helper.ts'], { importsOf })).toEqual([a]);
  });

  const folder = {
    name: 'folder',
    root: 'tests/folder',
    tags: ['test-only'],
    modulesUnderTest: [],
    targets: ['a', 'b', 'c'].map((f) => `test-device--${f}--${DEV}`),
    metadata: { runtimeAcceptance: [{ files: ['a.device.test.ts', 'b.device.test.ts', 'c.device.test.ts'] }] },
  };
  const filesOf = (changed, extra) => ownershipSelection([folder], { changed, ...extra }).tests.map((t) => t.file);

  it('selects an edited test file alone, not its record', () => {
    expect(filesOf(['tests/folder/b.device.test.ts'])).toEqual(['b.device.test.ts']);
  });

  it('selects a changed helper of a test folder by the files that import it, or every file when none does', () => {
    const importsOf = (ids) => new Set(ids.some((id) => !id.includes('--c--')) ? ['tests/folder/helper.ts'] : []);
    expect(filesOf(['tests/folder/helper.ts'], { importsOf })).toEqual(['a.device.test.ts', 'b.device.test.ts']);
    expect(filesOf(['tests/folder/frame.c'], { importsOf })).toHaveLength(3);
    expect(filesOf(['tests/folder/helper.ts'], { importsOf: () => new Set() })).toHaveLength(3);
  });

  it('selects the record with leaves and counts the change covered', () => {
    const file = 'tests/leafy/leafy.device.test.ts';
    const got = ownershipSelection([withLeaves], { changed: [file] });
    expect(got.tests.map((t) => [t.project, t.targets])).toEqual([['leafy', [`test-device--leafy--${DEV}`]]]);
    expect(got.covered.has(file)).toBe(true);
  });
});

describe('declaring area of a changed port binding', () => {
  const inputArea = {
    scope: ['runtime/platform/**'],
    areas: { 'platform-input': { globs: ['runtime/platform/input/**'], tests: ['core/ui:ui.device.test.ts'] } },
  };
  it('selects the area tests of a platform user of the changed declaration', () => {
    const got = portAreaSelection(projects, [{ file: 'ports/fw/input.toml', project: 'core/input' }], inputArea);
    expect(got.tests.map((t) => [t.project, t.changed])).toEqual([['core/ui', ['ports/fw/input.toml']]]);
  });

  it('ignores a user outside the platform modules and a file that is no port file', () => {
    const got = portAreaSelection(
      [...projects, { name: 'svc', root: 'services/svc', targets: [] }],
      [
        { file: 'ports/fw/input.toml', project: 'svc' },
        { file: 'runtime/platform/input/module.toml', project: 'core/input' },
      ],
      inputArea,
    );
    expect(got.tests).toEqual([]);
  });
});

describe('gate context against the base', () => {
  const decl = (...names) => names.map((n) => `[[hook]]\nname = "${n}"\n`).join('');
  const KEY = 'cf.input.hook.key_event';
  const owners = [
    { name: 'core/input', root: 'core/input' },
    { name: 'core/ui', root: 'core/ui' },
    { name: 'core/x', root: 'core/x' },
  ];
  const hit = (project, token) => ({ file: `${project}/src/a.rs`, token });
  // `sources`: ref -> { text of ports/fw/input.toml, hits }; the working tree is ref undefined.
  const ctx = ({ now = {}, before = {}, sources = {}, ...rest }) =>
    gateContext('/x', 'base' in rest ? rest.base : 'main', {
      read: (f) => now[f],
      show: (f) => before[f],
      projects: owners,
      usesSourceAt: (ref) => {
        const { text = decl(KEY), hits = [hit('core/input', KEY)] } = sources[ref] ?? sources.head ?? {};
        return { declarations: [{ file: 'ports/fw/input.toml', text }], hits };
      },
      deviceGlobs: () => [{ short: DEV, globs: [`ports/${DEV}-*.toml`] }],
    });
  const F = 'ports/fw/input.toml';

  it('names the users of a declaration added since the base', () => {
    expect(ctx({ now: { [F]: decl(KEY) } }).portUsers(F)).toEqual(['core/input']);
  });

  it('names the users of the entries that changed, not of an unchanged one', () => {
    const sources = {
      head: {
        text: decl(KEY, 'cf.b', 'cf.c'),
        hits: [hit('core/input', KEY), hit('core/ui', 'cf.b'), hit('core/x', 'cf.c')],
      },
    };
    const before = decl(KEY, 'cf.b');
    const now = decl(KEY, 'cf.b', 'cf.c');
    expect(ctx({ now: { [F]: now }, before: { [F]: before }, sources }).portUsers(F)).toEqual(['core/x']);
  });

  describe('what of an entry can change a build', () => {
    const fn = (extra = '', users = '["core/ui"]') => `[[fn]]\nname = "${KEY}"\naddr = 1\nusers = ${users}\n${extra}`;
    const hook = (users) => `[[hook]]\nname = "${KEY}"\nusers = ${users}\n`;
    const users = (before, now) => ctx({ now: { [F]: now }, before: { [F]: before } }).portUsers(F);
    const svc = (name) => `[[fn]]\nname = "${KEY}"\naddr = 1\nusers = ["core/ui", ${name}]\n`;

    it('ignores a change of the users of a function', () => {
      expect(users(fn(), fn('', '["core/ui", "core/runtime"]'))).toEqual([]);
    });
    it('ignores a change of doc', () => {
      expect(users(fn('doc = "a"\n'), fn('doc = "b"\n'))).toEqual([]);
    });
    it('selects the users of an entry whose address or bind changed', () => {
      expect(users(fn(), fn().replace('addr = 1', 'addr = 2'))).toEqual(['core/input']);
      expect(users(fn('bind = 1\n'), fn('bind = 2\n'))).toEqual(['core/input']);
    });
    it('selects the users of an entry added or removed', () => {
      expect(users('', fn())).toEqual(['core/input']);
      expect(users(fn(), '')).toEqual(['core/input']);
    });
    it('selects the users of a hook whose users changed: they decide an image hook from a service hook', () => {
      expect(users(hook('["core/runtime"]'), hook('["core/runtime", "core/services/x"]'))).toEqual(['core/input']);
    });
    it('selects only the service that joined or left the entry', () => {
      expect(users(fn(), svc('"core/services/x"'))).toEqual(['core/services/x']);
      expect(users(svc('"core/services/x"'), fn())).toEqual(['core/services/x']);
    });
    it('selects the users of the entry when a test fixture service joins it: no project to name', () => {
      expect(users(fn(), svc('"test/svc-test"'))).toEqual(['core/input']);
    });
  });

  describe('when the use index cannot be built', () => {
    const broken = (calls) => (ref) => {
      calls.push(ref);
      throw Object.assign(new Error('no index\nmore'), { remedy: 'REMEDY-A' });
    };
    const fail = (now, before, calls = []) =>
      gateContext('/x', 'main', {
        read: (f) => now[f],
        show: (f) => before[f],
        projects: owners,
        usesSourceAt: broken(calls),
        deviceGlobs: () => [],
      });
    const fn = (doc, users) => `[[fn]]\nname = "${KEY}"\naddr = 1\ndoc = "${doc}"\nusers = ${users}\n`;

    const stopOf = (usesSourceAt) => {
      const c = gateContext('/x', 'main', {
        read: () => fn('a', '["core/ui"]').replace('addr = 1', 'addr = 2'),
        show: () => fn('a', '["core/ui"]'),
        projects: owners,
        usesSourceAt,
        deviceGlobs: () => [],
      });
      try {
        c.portUsers(F);
      } catch (error) {
        return error;
      }
      return undefined;
    };
    it('stops when an entry changed, with the ref and the remedy of the failing reader', () => {
      const stop = stopOf(broken([]));
      expect(stop).toBeInstanceOf(GateStop);
      expect(stop.ref).toBe('the working tree');
      expect(stop.remedy).toBe('REMEDY-A');
    });
    it('names no remedy when the failing reader names none', () => {
      const stop = stopOf(() => {
        throw new Error('git grep failed');
      });
      expect(stop).toBeInstanceOf(GateStop);
      expect(stop.remedy).toBeUndefined();
    });
    it('does not fail when only doc or users changed', () => {
      const c = fail({ [F]: fn('b', '["core/ui", "core/x"]') }, { [F]: fn('a', '["core/ui"]') });
      expect(c.portUsers(F)).toEqual([]);
    });
    it('does not build the index when no entry changed', () => {
      const calls = [];
      const c = fail({ [F]: fn('a', '["core/ui"]') }, { [F]: fn('a', '["core/ui"]') }, calls);
      expect(c.portUsers(F)).toEqual([]);
      expect(calls).toEqual([]);
    });
    it('for a re-proof names the devices of a changed entry whose users cannot be read, and goes on', () => {
      const at = (devices) => `[[fn]]\nname = "${KEY}"\naddr = 1\n${devices}users = ["core/ui"]\n`;
      const unread = (devices) => {
        const got = [];
        const c = gateContext('/x', 'main', {
          read: () => at(devices).replace('addr = 1', 'addr = 2'),
          show: () => at(devices),
          projects: owners,
          usesSourceAt: broken([]),
          deviceGlobs: () => [{ short: 'dt2' }, { short: 'dn2' }].map((d) => ({ ...d, globs: [] })),
          onUnreadable: (d) => got.push(...d),
        });
        expect(c.portUsers(F)).toEqual([]);
        return [...new Set(got)];
      };
      expect(unread('devices = ["dt2"]\n')).toEqual(['dt2']);
      expect(unread('')).toEqual(['dt2', 'dn2']);
    });
    it('leaves the generated-port route wide, not failing', () => {
      const c = gateContext('/x', 'main', {
        read: () => '[[fn]]\nname = "a"\naddr = 2\n',
        show: () => '[[fn]]\nname = "a"\naddr = 1\n',
        projects: owners,
        usesSourceAt: broken([]),
        deviceGlobs: () => [{ short: DEV, globs: [`ports/${DEV}-*.toml`] }],
      });
      expect(c.portEntries(`ports/${DEV}-1.0.toml`)).toEqual({ users: [], wide: true });
    });
  });

  it('names the users of a declaration removed since the base: the file is gone, so none', () => {
    expect(ctx({ before: { [F]: decl(KEY) } }).portUsers(F)).toEqual([]);
  });

  it('counts every declaration as changed when no base is given', () => {
    expect(ctx({ now: { [F]: decl(KEY) }, before: { [F]: decl('cf.b') }, base: undefined }).portUsers(F)).toEqual([
      'core/input',
    ]);
  });

  it('unites the users of the base and the head: a use dropped together with an edit still selects', () => {
    const file = `ports/${DEV}-1.0.toml`;
    const sources = {
      main: { hits: [hit('core/ui', KEY)] },
      head: { hits: [hit('core/input', KEY)] },
    };
    const got = ctx({
      now: { [file]: GENERATED('before') },
      before: { [file]: GENERATED('replace') },
      sources,
    }).portEntries(file);
    expect([...got.users].toSorted()).toEqual(['core/input', 'core/ui']);
    expect(got.wide).toBe(false);
  });

  it('is wide when the only hit is in a file no project owns', () => {
    const file = `ports/${DEV}-1.0.toml`;
    const sources = { head: { hits: [{ file: 'loose/a.rs', token: KEY }] } };
    const got = ctx({
      now: { [file]: GENERATED('before') },
      before: { [file]: GENERATED('replace') },
      sources,
    }).portEntries(file);
    expect(got.wide).toBe(true);
  });

  it('is wide when a generated port file does not parse', () => {
    const file = `ports/${DEV}-1.0.toml`;
    const bad = ctx({ now: { [file]: '[[hook' }, before: { [file]: GENERATED('replace') } }).portEntries(file);
    expect(bad.wide).toBe(true);
  });

  it('is wide for a declaration file that was deleted or does not parse, not for a changed one', () => {
    expect(ctx({ before: { [F]: decl(KEY) } }).portWide(F)).toBe(true);
    expect(ctx({ now: { [F]: '[[hook' }, before: { [F]: decl(KEY) } }).portWide(F)).toBe(true);
    expect(ctx({ now: { [F]: decl(KEY, 'cf.b') }, before: { [F]: decl(KEY) } }).portWide(F)).toBe(false);
  });

  it('is wide when the use sources do not parse', () => {
    const file = `ports/${DEV}-1.0.toml`;
    const sources = { head: { text: '[[hook' } };
    const got = ctx({
      now: { [file]: GENERATED('before') },
      before: { [file]: GENERATED('replace') },
      sources,
    }).portEntries(file);
    expect(got.wide).toBe(true);
  });

  it('selects nothing when the changed entry is named by nothing at either ref', () => {
    const file = `ports/${DEV}-1.0.toml`;
    const sources = { head: { hits: [] } };
    const got = ctx({
      now: { [file]: GENERATED('before') },
      before: { [file]: GENERATED('replace') },
      sources,
    }).portEntries(file);
    expect(got).toEqual({ users: [], wide: false });
  });

  it('reads a generated port file against the base text', () => {
    const file = `ports/${DEV}-1.0.toml`;
    const port = (mode) => GENERATED(mode);
    const changed = ctx({ now: { [file]: port('before') }, before: { [file]: port('replace') } }).portEntries(file);
    expect(changed).toEqual({ users: ['core/input'], wide: false });
  });

  it('is wide for a generated port file without a base, a new one or a removed one', () => {
    const file = `ports/${DEV}-1.0.toml`;
    expect(ctx({ now: { [file]: GENERATED('before') }, base: undefined }).portEntries(file).wide).toBe(true);
    expect(ctx({ before: { [file]: GENERATED('before') } }).portEntries(file).wide).toBe(true);
    expect(ctx({ now: { [file]: GENERATED('before') } }).portEntries(file).wide).toBe(true);
  });

  it('leaves a file that is no generated port file alone', () => {
    expect(ctx({}).portEntries('ports/fw/input.toml')).toBeUndefined();
  });
});

describe('changedFiles', () => {
  const git = (_root, ...args) =>
    args[0] === 'diff'
      ? ['tools/a.mjs']
      : ['runtime/platform/dsp-link/host/target/x', 'runtime/platform/dsp-link/host/AGENTS.md'];
  it('leaves untracked files out of the gate selection and counts them', () => {
    expect(changedFiles('.', 'main', { untracked: false, git })).toEqual({
      files: ['tools/a.mjs'],
      ignoredUntracked: 2,
    });
  });
  it('keeps a tracked edit and, by hand, the untracked files', () => {
    expect(changedFiles('.', 'main', { git }).files).toHaveLength(3);
  });
  it('diffs against a head commit and ignores the working tree and untracked files', () => {
    const calls = [];
    const record = (_root, ...args) => {
      calls.push(args);
      return args[0] === 'merge-base' ? ['mergebase'] : ['tools/a.mjs'];
    };
    expect(changedFiles('.', 'x', { head: 'y', git: record })).toEqual({ files: ['tools/a.mjs'], ignoredUntracked: 0 });
    expect(calls).toEqual([
      ['merge-base', 'x', 'y'],
      ['diff', '--name-only', 'mergebase', 'y'],
    ]);
  });
});

describe('changed core objects, hash first', () => {
  const P = 'runtime/core/build/runtime.dko.json';
  const base = { [P]: { source_sha256: 'old', object_blob: 'b1' } };
  const run = (heads, ids = {}, b = base) =>
    changedObjectPaths({ paths: [P], heads, base: b, idOf: (hash) => ids[hash] });

  it('is unchanged when the hash of the sources is the base hash', () => {
    expect(run({ [P]: 'old' })).toEqual([]);
  });

  it('is unchanged when other sources build the same bytes (the published or the recorded object)', () => {
    expect(run({ [P]: 'new' }, { new: 'b1' })).toEqual([]);
  });

  it('is changed when the bytes differ', () => {
    expect(run({ [P]: 'new' }, { new: 'b2' })).toEqual([P]);
  });

  it('is changed when an answer is missing: no hash here, no base entry, no known bytes', () => {
    expect(run({ [P]: null })).toEqual([P]);
    expect(run({})).toEqual([P]);
    expect(run({ [P]: 'old' }, {}, {})).toEqual([P]);
    expect(run({ [P]: 'new' })).toEqual([P]);
  });
});

describe('committed objects during a gate run', () => {
  const state = (o) => new Map(Object.entries(o));

  it('reports a rewritten and a removed object, not a new one', () => {
    const before = state({ 'a/build/x.dko.json': '1', 'b/build/y.dko.json': '2', 'c/build/z.dko.json': '3' });
    const after = state({ 'a/build/x.dko.json': '1', 'b/build/y.dko.json': '9', 'd/build/w.dko.json': '4' });
    expect(changedObjects(before, after)).toEqual(['b/build/y.dko.json', 'c/build/z.dko.json']);
  });

  it('is silent when nothing moved and names the files and the fix when something did', () => {
    expect(changedObjects(state({ a: '1' }), state({ a: '1' }))).toEqual([]);
    expect(objectChangeMessage([])).toBe('');
    const message = objectChangeMessage(['runtime/core/build/runtime.dko.json']);
    expect(message).toContain('runtime/core/build/runtime.dko.json');
    expect(message).toContain('build --tree runtime');
  });
});

describe('driver modules under test of a record', () => {
  const BULK = 'packages/dk-session/src/bulk.ts';
  const SELECT = 'packages/dk-session/src/bulk-select.ts';
  const declarer = project('declarer', 'tests/declarer', ['usb']);
  declarer.metadata.runtimeAcceptance[0].driverSubjects = [BULK];
  const hubProjects = [
    declarer,
    { name: 'dk-session', root: 'packages/dk-session', modulesUnderTest: [], targets: [], metadata: {} },
  ];
  // no device run holds a driver file in its key (they are foundations): the record that declares one is selected by its own rule
  const sel = (changed) => ownershipSelection(hubProjects, { changed });

  it('selects the record of a declared module under test', () => {
    expect(sel([BULK]).tests.map((t) => t.project)).toEqual(['declarer']);
  });

  it('selects nothing for an undeclared driver file', () => {
    expect(sel([SELECT]).tests).toEqual([]);
  });
});

describe('prebuildPairs', () => {
  const projects = [
    { name: 'plusdrive-format', targets: ['cli', 'test'] },
    { name: 'daemons', targets: ['build'] },
    { name: 'app', targets: ['test-device', 'cli'] },
  ];
  const pairs = [{ project: 'app', target: 'test-device' }];
  it('is the task graph minus the selected tasks, as project and target pairs', () => {
    const ids = ['app:test-device', 'plusdrive-format:cli', 'daemons:build', 'daemons:build', 'app:cli'];
    expect(prebuildPairs(ids, pairs, projects)).toEqual([
      { project: 'plusdrive-format', target: 'cli' },
      { project: 'daemons', target: 'build' },
      { project: 'app', target: 'cli' },
    ]);
  });
  it('leaves out ids of a target the project does not define', () => {
    expect(prebuildPairs(['daemons:nope', 'daemons:build:production'], [], projects)).toEqual([]);
  });
  it('builds exact Nx calls; the device run repeats the selection with dependencies excluded', () => {
    const deps = prebuildPairs(['plusdrive-format:cli', 'daemons:build'], [], projects);
    expect(invocations(deps, projects)).toEqual([['run-many', '-t', 'cli,build', '-p', 'plusdrive-format,daemons']]);
    expect(excludingDependencies(invocations(pairs, projects))).toEqual([
      ['run-many', '-t', 'test-device', '-p', 'app', '--excludeTaskDependencies'],
    ]);
  });
});

describe('withBasicDeviceRuns', () => {
  it('replaces the basic device check aggregate by its device runs, once each', () => {
    const pairs = [
      { project: 'a', target: 'test-device--x--d1' },
      { project: 'gate-device-check-basic', target: 'device' },
    ];
    expect(withBasicDeviceRuns(pairs, ['a:test-device--x--d1', 'b:test-device--x--d1'])).toEqual([
      { project: 'a', target: 'test-device--x--d1' },
      { project: 'b', target: 'test-device--x--d1' },
    ]);
  });
});

describe('what affected reaches', () => {
  it('counts the selected files that have a device run affected reaches, not the ones Nx finds unchanged', () => {
    const tests = [
      { project: 'a', targets: ['test-device--x--d1'] },
      { project: 'b', targets: ['test-device--y--d1'] },
    ];
    expect(reachedTests(tests, new Set(['a:test-device--x--d1']))).toEqual([tests[0]]);
  });

  it('keeps the basic device check device runs affected reaches, in the order of the set', () => {
    const projects = [
      {
        name: 'gate-device-check-basic',
        targets: ['device'],
        targetDeps: { device: [{ projects: ['a', 'b'], target: 'test-device--x--d1' }] },
      },
    ];
    expect(reachedBasicDeviceRuns(projects, new Set(['b:test-device--x--d1']))).toEqual(['b:test-device--x--d1']);
  });
});

describe('invocations of a device selection', () => {
  const projects = [
    {
      name: 'core/runtime-machines-tests',
      targets: ['test-device--equiv--dn2', 'test-device--equiv--dt2', 'test-device--dn2'],
    },
    { name: 'core/services/fx-tests', targets: ['test-device--fx-pages--dn2', 'test-device--fx-pages--dt2'] },
    { name: 'core/runtime-tests', targets: ['test-device--dn2', 'test-device--reload--dn2'] },
  ];
  const pair = (project, target) => ({ project, target });

  it('puts per-file device runs of several projects in one call', () => {
    const pairs = [
      pair('core/runtime-machines-tests', 'test-device--equiv--dn2'),
      pair('core/services/fx-tests', 'test-device--fx-pages--dn2'),
      pair('core/services/fx-tests', 'test-device--fx-pages--dt2'),
      pair('core/runtime-tests', 'test-device--reload--dn2'),
    ];
    const calls = invocations(pairs, projects);
    expect(calls).toHaveLength(1);
    expect(calls[0].slice(0, 2)).toEqual(['run-many', '-t']);
    expect(calls[0][2].split(',').toSorted()).toEqual(pairs.map((p) => p.target).toSorted());
  });

  it('keeps a generic name that a project of the call defines without selecting it in its own call', () => {
    const pairs = [
      pair('core/runtime-tests', 'test-device--dn2'),
      pair('core/runtime-machines-tests', 'test-device--equiv--dn2'),
    ];
    expect(invocations(pairs, projects)).toEqual([
      ['run-many', '-t', 'test-device--equiv--dn2', '-p', 'core/runtime-machines-tests'],
      ['run-many', '-t', 'test-device--dn2', '-p', 'core/runtime-tests'],
    ]);
  });

  it('runs the product of a call as exactly the selection', () => {
    const pairs = [
      pair('core/runtime-machines-tests', 'test-device--equiv--dn2'),
      pair('core/runtime-tests', 'test-device--reload--dn2'),
      pair('core/runtime-machines-tests', 'test-device--dn2'),
      pair('core/runtime-tests', 'test-device--dn2'),
    ];
    const ran = new Set();
    for (const [, , ts, , ps] of invocations(pairs, projects))
      for (const n of ps.split(','))
        for (const t of ts.split(',')) if (projects.find((x) => x.name === n).targets.includes(t)) ran.add(`${n}:${t}`);
    expect([...ran].toSorted()).toEqual(pairs.map((p) => `${p.project}:${p.target}`).toSorted());
  });
});

describe('taskListProblems', () => {
  const pairs = [{ project: 'core/runtime-tests', target: 'test-device--reload--dn2' }];
  it('is empty when the graph is the selection', () => {
    expect(taskListProblems(['core/runtime-tests:test-device--reload--dn2'], pairs)).toEqual({
      extra: [],
      missing: [],
    });
  });
  it('names an unselected task and a missing one', () => {
    expect(taskListProblems(['core/runtime-machines-tests:test-device--dn2'], pairs)).toEqual({
      extra: ['core/runtime-machines-tests:test-device--dn2'],
      missing: ['core/runtime-tests:test-device--reload--dn2'],
    });
  });
});

// Task ids as `nx run-many ... --excludeTaskDependencies --graph=FILE` writes them (`tasks.tasks` keys, captured from a real call).
describe('taskListProblems on the real graph shape', () => {
  const ids = [
    'emulator-checkpoint-tests:test-device--ev',
    'emulator-reply-tests:test-device--ev',
    'core/digikit-menu-memory-tests:test-device--ev',
  ];
  const pairs = ids.map((id) => ({ project: id.split(':')[0], target: id.split(':')[1] }));
  it('passes for the selection itself', () => {
    expect(taskListProblems(ids, pairs)).toEqual({ extra: [], missing: [] });
  });
  it('names a dropped target as missing and an added one as extra', () => {
    expect(taskListProblems(ids, pairs.slice(1))).toEqual({ extra: [ids[0]], missing: [] });
    expect(taskListProblems(ids.slice(1), pairs)).toEqual({ extra: [], missing: [ids[0]] });
  });
});

describe('basic device check for an edit of device patch sets', () => {
  const deviceRun = 'a:test-device--x--d1';
  const projects = [
    {
      name: 'gate-device-check-basic',
      targets: ['device'],
      targetDeps: { device: [{ projects: ['a'], target: 'test-device--x--d1' }] },
    },
  ];
  const decide = (reasons) =>
    selectedPairs(
      projects,
      {
        tests: [],
        deviceFiles: [],
        reached: new Set([deviceRun]),
        changed: ['devices/d1.toml', ...reasonFiles(new Map(Object.entries(reasons)))],
        inputs: reasonFiles(new Map(Object.entries(reasons))),
        deviceSetFiles: ['devices/d1.toml'],
        deviceSets: {},
      },
      { base: 'origin/main', gate: true },
    ).basicCheck.length;

  it('decides by the sets alone when nothing else changed', () => {
    expect(decide({ [deviceRun]: [{ kind: 'input-file', file: 'devices/d1.toml', pattern: 'devices/**' }] })).toBe(0);
  });

  it('lets Nx decide when a lockfile or a project.json changed with it', () => {
    expect(decide({ [deviceRun]: [{ kind: 'moved-ecosystem', file: 'pnpm-lock.yaml' }] })).toBe(1);
    expect(decide({ [deviceRun]: [{ kind: 'project-configuration', file: 'tests/t/project.json' }] })).toBe(1);
  });
});

describe('device check for a change confined to harness groups (config/gate.json)', () => {
  const session = 'packages/test-support/src/device/session.ts';
  const waits = 'packages/test-support/src/rig/waits.ts';
  const pages = 'tests/regression/runtime/fx-pages-ui.ts';
  const full = 'a:test-device--x--d1';
  const harness = 'a:test-device--y--d1';
  const pageRun = 'a:test-device--z--d1';
  const projects = [
    {
      name: 'gate-device-check-basic',
      targets: ['device', 'harness-device-check', 'fx-pages-ui-device-check'],
      targetDeps: {
        device: [
          { projects: ['a'], target: 'test-device--x--d1' },
          { projects: ['a'], target: 'test-device--y--d1' },
          { projects: ['a'], target: 'test-device--z--d1' },
        ],
        'harness-device-check': [{ projects: ['a'], target: 'test-device--y--d1' }],
        'fx-pages-ui-device-check': [
          { projects: ['a'], target: 'test-device--y--d1' },
          { projects: ['a'], target: 'test-device--z--d1' },
        ],
      },
    },
  ];
  // `read`: the changed files some task has as an input (a document is read by none)
  const choose = ({ changed, read = changed, mapped = [], areaGoverned = [] }) => {
    const reasons = new Map([
      [full, read.map((file) => ({ kind: 'input-file', file }))],
      [harness, []],
      [pageRun, []],
    ]);
    // the one predicate of the ownership selection, as baseSelection feeds it: the files an area governs are left out of `changed`, not of `allChanged`
    const owned = ownershipSelection([], {
      changed: changed.filter((f) => !areaGoverned.includes(f)),
      allChanged: changed,
    });
    return selectedPairs(
      projects,
      {
        tests: [],
        deviceFiles: [],
        reached: new Set([full, harness, pageRun]),
        changed,
        inputs: reasonFiles(reasons),
        harnessFiles: owned.harnessFiles,
        groupOnly: owned.groupOnly,
        groupNames: owned.groupNames,
        mapped,
        areaGoverned,
      },
      { base: 'origin/main', gate: true },
    );
  };

  it('runs the device check of the group when every changed input is a file of it', () => {
    const got = choose({ changed: [session, waits] });
    expect(got.basicCheck).toEqual([groupDeviceCheck('harness')]);
    expect(got.basicDeviceRuns).toEqual([harness]);
  });

  it('runs the union of the device checks when the change spans two groups, each run once', () => {
    const got = choose({ changed: [session, pages] });
    expect(got.basicCheck).toEqual([groupDeviceCheck('harness'), groupDeviceCheck('fx-pages-ui')]);
    expect(got.basicDeviceRuns).toEqual([harness, pageRun]);
  });

  it('keeps the full basic device check when one changed input is no group file, and when no group file changed', () => {
    expect(choose({ changed: [session, 'r/x.rs'] }).basicCheck).toEqual([DEVICE_CHECK_BASIC]);
    expect(choose({ changed: ['r/x.rs'] }).basicCheck).toEqual([DEVICE_CHECK_BASIC]);
  });

  it('keeps the full basic device check when a rule-governed file rides with a group file, though no task reads it', () => {
    const changed = [session, 'ports/fw/x.toml'];
    const ported = choose({ changed, read: [session], mapped: [{ file: changed[1], project: 'p' }] });
    expect(ported.basicCheck).toEqual([DEVICE_CHECK_BASIC]);
    const area = choose({ changed, read: [session], areaGoverned: [changed[1]] });
    expect(area.basicCheck).toEqual([DEVICE_CHECK_BASIC]);
  });

  it('adds the harness canary, not the full check, for a change to test code alone', () => {
    const rig = 'packages/test-support/src/safety/write-safety.ts';
    expect(choose({ changed: [rig] }).basicCheck).toEqual([groupDeviceCheck('harness')]);
    expect(choose({ changed: [rig, 'docs/x.md'], read: [rig] }).basicCheck).toEqual([groupDeviceCheck('harness')]);
    expect(choose({ changed: [rig, 'r/x.rs'] }).basicCheck).toEqual([DEVICE_CHECK_BASIC]);
  });

  it('lets a changed file that no task reads (a document) ride with the group files', () => {
    const got = choose({ changed: [pages, 'docs/x.md'], read: [pages] });
    expect(got.basicCheck).toEqual([groupDeviceCheck('fx-pages-ui')]);
  });

  it('keeps the full basic device check for a group file with a file no rule reads (one predicate, not a looser one in the hub)', () => {
    const got = choose({ changed: [pages, 'tools/x/unread.txt'], read: [pages] });
    expect(got.basicCheck).toEqual([DEVICE_CHECK_BASIC]);
    expect(got.basicDeviceRuns).toEqual([full, harness, pageRun]);
  });
});

describe('harness groups', () => {
  const projects = [
    { name: '@digi/test-support', root: 'packages/test-support', modulesUnderTest: [], targets: [], metadata: {} },
    { name: 'other', root: 'packages/other', modulesUnderTest: [], targets: [], metadata: {} },
    project('suite', 'tests/suite', ['t']),
  ];
  const sel = (changed) =>
    ownershipSelection(projects, {
      changed,
      importsOf: () =>
        new Set(['packages/test-support/src/device/session.ts', 'packages/test-support/src/card/system-package.ts']),
    });
  it('names the changed files of the groups: the session, not the card builder', () => {
    const got = sel([
      'packages/test-support/src/device/session.ts',
      'packages/test-support/src/card/system-package.ts',
      'packages/other/src/b.ts',
      'tests/regression/runtime/fx-track-ui.ts',
    ]);
    expect(got.harnessFiles).toEqual([
      'packages/test-support/src/device/session.ts',
      'tests/regression/runtime/fx-track-ui.ts',
    ]);
    expect(harnessGroupOf('tests/regression/runtime/fx-track-ui.ts')).toBe('fx-track-ui');
    expect(harnessGroupOf('packages/test-support/src/card/system-package.ts')).toBeUndefined();
  });
  it('selects no importer for a group file of a group-only change and keeps the importers of any other file', () => {
    expect(sel(['packages/test-support/src/device/session.ts']).tests).toEqual([]);
    expect(sel(['packages/test-support/src/device/session.ts', 'docs/x.md']).tests).toEqual([]);
    // with another changed file today's rules apply to the group file too
    expect(
      sel(['packages/test-support/src/device/session.ts', 'packages/other/src/b.ts']).tests.map((t) => t.project),
    ).toEqual(['suite']);
    expect(sel(['packages/test-support/src/card/system-package.ts']).tests.map((t) => t.project)).toEqual(['suite']);
  });
});

describe('harness group importers', () => {
  const groups = [
    { name: 'ops', files: ['u/ops.ts'], contract: 'u/ops.test.ts', deviceCheck: 'ops-check', dependents: ['menus'] },
    { name: 'menus', files: ['u/menus.ts'], contract: 'u/menus.test.ts', deviceCheck: 'menus-check' },
    {
      name: 'pages',
      files: ['u/pages.ts'],
      contract: 'u/pages.test.ts',
      deviceCheck: 'pages-check',
      consumers: ['u/suite.ts'],
    },
    { name: 'api', api: true, files: ['u/session.ts'], contract: 'u/api.test.ts', deviceCheck: 'api-check' },
  ];
  const projects = [project('suite', 'tests/suite', ['t'])];
  const importers = {
    'u/ops.ts': ['u/menus.ts', 'u/ops.test.ts', 'tests/suite/t.device.test.ts'],
    'u/pages.ts': ['u/suite.ts'],
    'u/session.ts': ['u/anything.ts', 'u/menus.ts'],
  };
  const sel = (changed, table = importers) =>
    ownershipSelection(projects, {
      changed,
      groups,
      importersOf: (f) => table[f] ?? [],
      importsOf: () => new Set(['u/ops.ts', 'u/pages.ts', 'u/session.ts']),
    });

  it('keeps a change to a group file group-only when its importers are its group, a declared dependent group, a declared consumer or a test', () => {
    expect(sel(['u/pages.ts'])).toMatchObject({ groupOnly: true, groupNames: ['pages'], groupLeaks: [] });
    expect(sel(['u/pages.ts']).tests).toEqual([]);
  });

  it('joins the group of an importer: a panel-ops edit selects its own group and the dependent group, and no importer test', () => {
    const got = sel(['u/ops.ts']);
    expect(got).toMatchObject({ groupOnly: true, groupNames: ['ops', 'menus'] });
    expect(got.tests).toEqual([]);
  });

  it("falls back to today's rules for a group file imported outside every group: the importers' tests, no group check", () => {
    const got = sel(['u/ops.ts'], { 'u/ops.ts': ['u/menus.ts', 'u/kit.ts'] });
    expect(got.groupOnly).toBe(false);
    expect(got.groupNames).toEqual([]);
    expect(got.groupLeaks).toEqual([{ file: 'u/ops.ts', leaks: ['u/kit.ts'] }]);
    expect(got.tests.map((t) => t.project)).toEqual(['suite']);
  });

  it('falls back for the whole change when one of its group files leaks', () => {
    const got = sel(['u/pages.ts', 'u/ops.ts'], { 'u/ops.ts': ['u/kit.ts'] });
    expect(got.groupOnly).toBe(false);
  });

  it('does not look at the importers of an api group', () => {
    expect(sel(['u/session.ts'])).toMatchObject({ groupOnly: true, groupNames: ['api'] });
  });

  it('lists no leak for an api group file whose direct importer is a device test or a kit outside every group', () => {
    const table = { 'u/session.ts': ['u/kit.ts', 'u/x.device.test.ts'] };
    expect(groupImporters('u/session.ts', (f) => table[f] ?? [], groups)).toEqual({
      group: 'api',
      joins: [],
      leaks: [],
      undeclared: [],
    });
  });

  it('reports an importer in another group the config does not name as undeclared, and joins it', () => {
    const table = { 'u/menus.ts': ['u/ops.ts'] };
    expect(groupImporters('u/menus.ts', (f) => table[f] ?? [], groups)).toMatchObject({
      joins: ['ops'],
      undeclared: ['u/ops.ts'],
      leaks: [],
    });
    expect(groupImporters('u/ops.ts', (f) => importers[f] ?? [], groups).undeclared).toEqual([]);
  });
});

describe('conformance cells', () => {
  const cells = ['cell/one:test-conformance', 'cell/two:test-conformance', 'core/ui:test-device'];
  const owners = [
    { name: 'conformance', root: 'tests/conformance' },
    { name: 'cell/one', root: 'cells/one' },
    { name: 'cell/two', root: 'cells/two' },
  ];
  it('runs every cell when a file they all load changes', () => {
    expect(ownedConformance(cells, owners, ['tests/conformance/load.ts'])).toEqual(cells.slice(0, 2));
  });
  it('runs only the cell of the module whose source changed', () => {
    expect(ownedConformance(cells, owners, ['cells/two/src/lib.rs'])).toEqual([cells[1]]);
  });
});
