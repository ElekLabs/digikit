// Selector rules of the merge gate over fixture file lists (docs/TESTING.md "Runtime areas", "Nx gate"): the platform area map, the users of
// a changed port declaration and the rule for a hand-edited device file.
import { describe, expect, it } from 'vitest';
import { deviceShorts } from '../device-files.mjs';
import { ownershipSelection } from '../device-owners.mjs';
import { gateContext, selectableChanges } from '../gate-context.mjs';
import { objectGated } from '../object-feeds.mjs';
import { changedObjects, objectChangeMessage } from '../object-state.mjs';
import { portEntryUsers } from '../port-entries.mjs';
import { areaSelection, checkComplete, classify, loadAreas, portAreaSelection } from '../runtime-areas.mjs';
import { applyConfinement, confinedToSelection, isDocumentationFile } from '../selection-files.mjs';
import {
  changedFiles,
  excludingDependencies,
  FAN_OUT_LIMIT,
  invocations,
  taskListProblems,
  prebuildPairs,
  withSmokeHalves,
  smokeSelected,
  reachedSmokeHalves,
  reachedTests,
} from '../test-subset.mjs';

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
  subjects: [],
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

  it('keeps every half of the device for a wide change of a port file', () => {
    const got = select([`ports/${DEV}-1.0.toml`], { users: [], wide: true });
    expect(got.tests).toEqual([]);
    expect(got.devices).toEqual([DEV]);
  });

  it('keeps every half of the device for a hand-edited device file', () => {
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

  it('selects the full-tier halves of an edited full-tier-only record, and skips it for a change of its subject', () => {
    const full = {
      ...project('full', 'tests/full', ['full']),
      targets: ['test-device-full', `test-device-full--${DEV}`],
      subjects: ['tests/other'],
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
      subjects: [],
      targets: [`test-device--a--${DEV}`, `test-device-full--b--${DEV}`],
      metadata: { runtimeAcceptance: [{ files: ['a.device.test.ts', 'b.device.test.ts'] }] },
    };
    const only = (changed, extra = {}) =>
      ownershipSelection([two], { changed, ...extra }).tests.map((t) => [t.file, t.targets]);
    const a = ['a.device.test.ts', [`test-device--a--${DEV}`]];
    const b = ['b.device.test.ts', [`test-device-full--b--${DEV}`]];
    expect(only(['tests/two/a.device.test.ts'])).toEqual([a]);
    expect(only(['tests/two/b.device.test.ts'])).toEqual([a, b]);
    // a helper only a imports selects the record, but not b's halves
    const closureOf = (_root, f) => (f === 'a.device.test.ts' ? ['tests/two/helper.ts'] : []);
    expect(only(['tests/two/helper.ts'], { closureOf })).toEqual([a]);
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
    expect([...got.users].sort()).toEqual(['core/input', 'core/ui']);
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

  it('is wide when the changed entry is named by nothing at either ref', () => {
    const file = `ports/${DEV}-1.0.toml`;
    const sources = { head: { hits: [] } };
    const got = ctx({
      now: { [file]: GENERATED('before') },
      before: { [file]: GENERATED('replace') },
      sources,
    }).portEntries(file);
    expect(got.wide).toBe(true);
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

describe('gate selection files', () => {
  const lfoArea = {
    scope: ['runtime/platform/**'],
    areas: { 'platform-lfo': { globs: ['runtime/platform/lfo/**'], tests: ['core/ui:ui.device.test.ts'] } },
  };
  const halves = [`core/ui:test-device--ui--${DEV}`];

  const auto = {
    tests: [{ project: 'core/ui', file: 'ui.device.test.ts' }],
    deviceFiles: ['devices/x.toml'],
    changed: [],
  };
  const namedTest = { project: 'core/lfo', file: 'lfo.device.test.ts' };
  const tests = (sel) => sel.tests.map((t) => t.project);

  it('plans no automatic test, device file or smoke for a diff confined to the selection files', () => {
    const changed = ['tools/nx/runtime-areas.json', 'tools/nx/test-subset.mjs', 'tools/nx/tests/selection.test.mjs'];
    const sel = applyConfinement(auto, [], changed);
    expect(sel.tests).toEqual([]);
    expect(sel.deviceFiles).toEqual([]);
    expect(smokeSelected(changed, halves)).toBe(false);
  });

  it('plans no test and no smoke for a documentation-only diff', () => {
    const changed = ['docs/TESTING.md', 'docs/findings/1-x.md'];
    expect(changed.every(isDocumentationFile)).toBe(true);
    const sel = applyConfinement(auto, [], changed);
    expect(sel.tests).toEqual([]);
    expect(sel.deviceFiles).toEqual([]);
    expect(smokeSelected(changed, halves)).toBe(false);
  });

  it('selects normally when documentation changes with a platform file', () => {
    const changed = ['docs/TESTING.md', 'runtime/platform/lfo/src/cf/lfo.c'];
    expect(confinedToSelection(changed)).toBe(false);
    expect(tests(applyConfinement(auto, [], changed))).toEqual(['core/ui']);
    expect(smokeSelected(changed, halves)).toBe(true);
  });

  it('keeps the tests the user named when the diff is confined', () => {
    expect(tests(applyConfinement(auto, [namedTest], ['tools/nx/test-subset.mjs']))).toEqual(['core/lfo']);
  });

  it.each([
    ['a platform file', 'runtime/platform/lfo/src/cf/lfo.c'],
    ['a device file', 'devices/x.toml'],
    ['a test file', 'modules/fx/a/b/tests/b.device.test.ts'],
    ['the device test key policy', 'tools/nx/device-test-keys.mjs'],
  ])('selects normally when a selection file changes with %s', (_name, other) => {
    const changed = ['tools/nx/device-owners.mjs', other];
    expect(confinedToSelection(changed)).toBe(false);
    const sel = applyConfinement(auto, [namedTest, auto.tests[0]], changed);
    expect(tests(sel)).toEqual(['core/ui', 'core/lfo']);
    expect(sel.deviceFiles).toEqual(['devices/x.toml']);
    expect(smokeSelected(changed, halves)).toBe(true);
  });

  it('still selects the area and the smoke set when a platform file changes with a selection file', () => {
    const changed = ['tools/nx/device-owners.mjs', 'runtime/platform/lfo/src/cf/lfo.c'];
    expect(confinedToSelection(changed)).toBe(false);
    expect(areaSelection(projects, changed, lfoArea).tests.map((t) => t.project)).toEqual(['core/ui']);
    expect(smokeSelected(changed, halves)).toBe(true);
  });

  it('keeps the smoke set off when affected reaches none of its halves', () => {
    expect(smokeSelected(['runtime/platform/lfo/src/cf/lfo.c'], [])).toBe(false);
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

describe('provenance-only built objects', () => {
  const O = 'runtime/core/build/package.dko.json';
  const object = (extra) =>
    JSON.stringify({ source_sha256: 'a', toolchain: { cflags: ['-O1'], name: 'cc' }, sections: [1, 2], ...extra });
  const ctx = (now, before) =>
    gateContext('/x', 'main', {
      read: (f) => ({ [O]: now })[f],
      show: (f) => ({ [O]: before })[f],
      deviceGlobs: () => [],
    });
  const selectable = (c, files) => selectableChanges(files, c).files;

  it('selects nothing when only source_sha256 and toolchain.cflags differ', () => {
    const c = ctx(object({ source_sha256: 'b', toolchain: { cflags: ['-O2'], name: 'cc' } }), object());
    expect(c.provenanceOnly(O)).toBe(true);
    expect(selectableChanges([O], c)).toEqual({ files: [], provenanceOnly: [O] });
  });

  it('selects a file deleted in head', () => {
    expect(selectable(ctx(undefined, object()), [O])).toEqual([O]);
  });

  it('selects a field-order change', () => {
    const swapped = JSON.stringify({
      sections: [1, 2],
      toolchain: { cflags: ['-O1'], name: 'cc' },
      source_sha256: 'a',
    });
    expect(selectable(ctx(swapped, object()), [O])).toEqual([O]);
  });

  it('selects an array element order change', () => {
    expect(selectable(ctx(object({ sections: [2, 1] }), object()), [O])).toEqual([O]);
  });

  it('selects a file that is not an object', () => {
    expect(selectable(ctx('not json', object()), [O])).toEqual([O]);
  });

  it('selects normally when a section or the ABI differs', () => {
    expect(ctx(object({ sections: [1, 3] }), object()).provenanceOnly(O)).toBe(false);
    expect(ctx(object({ abi: 2 }), object()).provenanceOnly(O)).toBe(false);
  });

  it('keeps the area of a real source file next to a provenance-only object', () => {
    const c = ctx(object({ source_sha256: 'b' }), object());
    const src = 'runtime/core/src/rs/src/admin_cmds.rs';
    expect(selectable(c, [O, src])).toEqual([src]);
  });

  it('does not treat a new object or another file as provenance-only', () => {
    expect(ctx(object(), undefined).provenanceOnly(O)).toBe(false);
    expect(ctx(object(), object()).provenanceOnly('runtime/core/src/x.rs')).toBe(false);
  });
});

describe('area byte gate', () => {
  const SRC = 'runtime/core/sdk/src/gen_sdk.rs';
  const OBJ = 'runtime/core/build/runtime.dko.json';
  const fixture = {
    scope: ['runtime/core/**'],
    exclude: [],
    testSources: [],
    hostProven: [],
    areas: { resident: { bytes: [OBJ], globs: [SRC, OBJ], tests: ['core/ui:ui.device.test.ts'] } },
  };
  const feeds = { [SRC]: { objects: [OBJ, 'services/fx/dks/build/fx.dko.json'], artifact: true } };
  const run = (changed, differs, f = feeds) =>
    areaSelection(projects, changed, fixture, { feeds: (x) => f[x], differs: new Set(differs) });

  it('selects no test for a source whose area object is unchanged, though it feeds artifacts and other objects', () => {
    const got = run([SRC], []);
    expect(got.tests).toEqual([]);
    expect(got.governed.has(SRC)).toBe(true);
  });

  it('keeps the area when only another object the file feeds changed', () => {
    expect(run([SRC], ['services/fx/dks/build/fx.dko.json']).tests.map((t) => t.project)).toEqual(['core/ui']);
  });

  it('selects the area when its object changed beyond provenance', () => {
    expect(run([SRC, OBJ], [OBJ]).tests.map((t) => t.project)).toEqual(['core/ui']);
  });

  it('keeps the glob rule for a file that feeds none of the area objects', () => {
    expect(run([SRC], [], { [SRC]: { objects: [], artifact: false } }).tests.map((t) => t.project)).toEqual([
      'core/ui',
    ]);
  });
});

describe('object-gated selection', () => {
  const SRC = 'runtime/core/src/rs/src/a.rs';
  const OBJ = 'runtime/core/build/runtime.dko.json';
  const feedsOnly = { [SRC]: { objects: [OBJ], artifact: false } };
  const gate = (files, feeds, differs) => objectGated(files, (f) => feeds[f], new Set(differs));

  it('selects none for a source that feeds only objects that did not change', () => {
    expect(gate([SRC], feedsOnly, [])).toEqual({ unchanged: [{ file: SRC, objects: [OBJ] }], kept: [] });
  });

  it('keeps a source whose object changed beyond provenance', () => {
    expect(gate([SRC], feedsOnly, [OBJ])).toEqual({ unchanged: [], kept: [SRC] });
  });

  it('treats a provenance-only object diff as unchanged (the object is not in the differing set)', () => {
    const O = OBJ;
    const c = gateContext('/x', 'main', {
      read: () => JSON.stringify({ source_sha256: 'b', sections: [1] }),
      show: () => JSON.stringify({ source_sha256: 'a', sections: [1] }),
      deviceGlobs: () => [],
    });
    const { files } = selectableChanges([O], c);
    expect(gate([SRC], feedsOnly, files)).toEqual({ unchanged: [{ file: SRC, objects: [O] }], kept: [] });
  });

  it("keeps today's rule for a source that also feeds a pack, a daemon or a CLI", () => {
    const feeds = { [SRC]: { objects: [OBJ], artifact: true } };
    expect(gate([SRC], feeds, [])).toEqual({ unchanged: [], kept: [SRC] });
  });

  it('keeps a file the graph does not know or that feeds no object', () => {
    expect(gate(['x/unknown.rs'], {}, [])).toEqual({ unchanged: [], kept: ['x/unknown.rs'] });
    expect(gate([SRC], { [SRC]: { objects: [], artifact: false } }, [])).toEqual({ unchanged: [], kept: [SRC] });
  });
});

describe('committed objects during a gate run', () => {
  const state = (o) => new Map(Object.entries(o));

  it('reports a rewritten, a new and a removed object', () => {
    const before = state({ 'a/build/x.dko.json': '1', 'b/build/y.dko.json': '2', 'c/build/z.dko.json': '3' });
    const after = state({ 'a/build/x.dko.json': '1', 'b/build/y.dko.json': '9', 'd/build/w.dko.json': '4' });
    expect(changedObjects(before, after)).toEqual(['b/build/y.dko.json', 'c/build/z.dko.json', 'd/build/w.dko.json']);
  });

  it('is silent when nothing moved and names the files and the fix when something did', () => {
    expect(changedObjects(state({ a: '1' }), state({ a: '1' }))).toEqual([]);
    expect(objectChangeMessage([])).toBe('');
    const message = objectChangeMessage(['runtime/core/build/runtime.dko.json']);
    expect(message).toContain('runtime/core/build/runtime.dko.json');
    expect(message).toContain('rebuild and commit');
  });
});

describe('hub files (imported by more than FAN_OUT_LIMIT device test files)', () => {
  const many = (n) => Array.from({ length: n }, (_, i) => `t${i}`);
  const hubProjects = [
    { ...project('suite', 'tests/suite', many(FAN_OUT_LIMIT + 1)), subjects: [] },
    { ...project('named', 'tests/named', ['named']), subjects: ['pkg/driver'] },
    { name: 'pkg/driver', root: 'packages/driver', subjects: [], targets: [], metadata: {} },
  ];
  // Every test of `suite` imports packages/driver/src/a.ts; only `named` and the first suite test import b.ts.
  const closureOf = (root, file) => [
    'packages/driver/src/a.ts',
    ...(root === 'tests/named' || file === 't0.device.test.ts' ? ['packages/driver/src/b.ts'] : []),
  ];
  const sel = (changed) => ownershipSelection(hubProjects, { changed, closureOf });

  it('selects the tests naming the owner, not the importers, and reports the hub', () => {
    const got = sel(['packages/driver/src/a.ts']);
    expect(got.tests.map((t) => t.project)).toEqual(['named']);
    expect(got.hubs.map((h) => [h.file, h.count, h.project])).toEqual([
      ['packages/driver/src/a.ts', FAN_OUT_LIMIT + 2, 'pkg/driver'],
    ]);
    expect(got.hubNotes[0]).toMatch(
      /a\.ts: imported by 27 device test files \(limit 25\), a hub: selects the smoke set/,
    );
  });

  it('keeps the importers of a file below the limit', () => {
    const got = sel(['packages/driver/src/b.ts']);
    expect([...new Set(got.tests.map((t) => t.project))].sort()).toEqual(['named', 'suite']);
    expect(got.hubs).toEqual([]);
  });

  it('treats a file imported by exactly the limit as no hub', () => {
    const edge = [
      { ...project('suite', 'tests/suite', many(FAN_OUT_LIMIT)), subjects: [] },
      { name: 'pkg/driver', root: 'packages/driver', subjects: [], targets: [], metadata: {} },
    ];
    const got = ownershipSelection(edge, {
      changed: ['packages/driver/src/a.ts'],
      closureOf: () => ['packages/driver/src/a.ts'],
    });
    expect(got.hubs).toEqual([]);
    expect(got.tests).toHaveLength(FAN_OUT_LIMIT);
  });

  it('makes a test-support or dk-session file a hub', () => {
    const support = [
      ...hubProjects,
      { name: 'test-support', root: 'packages/test-support', subjects: [], targets: [], metadata: {} },
    ];
    for (const file of ['packages/test-support/src/session.ts', 'packages/dk-session/src/waits.ts']) {
      const got = ownershipSelection(support, { changed: [file], closureOf: () => [file] });
      expect(got.hubs.map((h) => h.file)).toEqual([file]);
    }
  });
});

describe('driver subjects of a record', () => {
  const BULK = 'packages/dk-session/src/bulk.ts';
  const SELECT = 'packages/dk-session/src/bulk-select.ts';
  const many = (n) => Array.from({ length: n }, (_, i) => `t${i}`);
  const declarer = project('declarer', 'tests/declarer', ['usb']);
  declarer.metadata.runtimeAcceptance[0].driverSubjects = [BULK];
  const hubProjects = [
    { ...project('suite', 'tests/suite', many(FAN_OUT_LIMIT + 1)), subjects: [] },
    declarer,
    { name: 'dk-session', root: 'packages/dk-session', subjects: [], targets: [], metadata: {} },
  ];
  // every test reaches both files through a barrel: both are hubs
  const sel = (changed) => ownershipSelection(hubProjects, { changed, closureOf: () => [BULK, SELECT] });

  it('selects the record of a declared subject although the file is a hub', () => {
    const got = sel([BULK]);
    expect(got.hubs.map((h) => h.file)).toEqual([BULK]);
    expect(got.tests.map((t) => t.project)).toEqual(['declarer']);
  });

  it('selects nothing for an undeclared hub', () => {
    const got = sel([SELECT]);
    expect(got.hubs.map((h) => h.file)).toEqual([SELECT]);
    expect(got.tests).toEqual([]);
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

describe('withSmokeHalves', () => {
  it('replaces the smoke aggregate by its halves, once each', () => {
    const pairs = [
      { project: 'a', target: 'test-device--x--d1' },
      { project: 'gate-device-smoke', target: 'device' },
    ];
    expect(withSmokeHalves(pairs, ['a:test-device--x--d1', 'b:test-device--x--d1'])).toEqual([
      { project: 'a', target: 'test-device--x--d1' },
      { project: 'b', target: 'test-device--x--d1' },
    ]);
  });
});

describe('what affected reaches', () => {
  it('counts the selected files that have a half affected reaches, not the ones Nx finds unchanged', () => {
    const tests = [
      { project: 'a', targets: ['test-device--x--d1'] },
      { project: 'b', targets: ['test-device--y--d1'] },
    ];
    expect(reachedTests(tests, new Set(['a:test-device--x--d1']))).toEqual([tests[0]]);
  });

  it('keeps the smoke halves affected reaches, in the order of the set', () => {
    const projects = [
      {
        name: 'gate-device-smoke',
        targets: ['device'],
        targetDeps: { device: [{ projects: ['a', 'b'], target: 'test-device--x--d1' }] },
      },
    ];
    expect(reachedSmokeHalves(projects, new Set(['b:test-device--x--d1']))).toEqual(['b:test-device--x--d1']);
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

  it('puts per-file halves of several projects in one call', () => {
    const pairs = [
      pair('core/runtime-machines-tests', 'test-device--equiv--dn2'),
      pair('core/services/fx-tests', 'test-device--fx-pages--dn2'),
      pair('core/services/fx-tests', 'test-device--fx-pages--dt2'),
      pair('core/runtime-tests', 'test-device--reload--dn2'),
    ];
    const calls = invocations(pairs, projects);
    expect(calls).toHaveLength(1);
    expect(calls[0].slice(0, 2)).toEqual(['run-many', '-t']);
    expect(calls[0][2].split(',').sort()).toEqual(pairs.map((p) => p.target).sort());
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
    expect([...ran].sort()).toEqual(pairs.map((p) => `${p.project}:${p.target}`).sort());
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
