import { describe, expect, it } from 'vitest';
import { DEVICES, ownershipSelection } from '../device-owners.mjs';
import { buildIndex, declarations, entriesOf, isWide, unionIndex } from '../port-uses.mjs';

const text = `[[hook]]
name = "cf.page.hook.draw"
site = "cf.page.site.draw"
exits = ["cf.page.site.draw_exit + 12"]
[[site]]
name = "cf.page.site.draw"
[[site]]
name = "cf.page.site.draw_exit"
`;
const param = '[[data]]\nname = "cf.param.data.row"\n';
const decls = declarations(
  [
    { file: 'ports/fw/page.toml', text },
    { file: 'ports/fw/param.toml', text: param },
  ],
  { 'ports/fw/param.toml': 'core/rows' },
);
const owner = (file) => file.split('/')[0];
const index = (hits) => buildIndex({ decls, hits, ownerOf: owner });
const names = new Set(['cf.a.fn.b', 'cf.a.hook.h', 'cf.a.hook.h2']);

describe('entriesOf', () => {
  const with_ref = new Set([...names, 'cf.a.fn.c', 'cf.a.fn.c.ref.1', 'cf.a.fn.c.ref.2']);
  it('strips the suffix of an exit, a number or a fill and keeps the longest entry', () => {
    expect(entriesOf('cf.a.hook.h.exit.1', names)).toEqual(['cf.a.hook.h']);
    expect(entriesOf('hook.cf.a.hook.h.stock', names)).toEqual(['cf.a.hook.h']);
    expect(entriesOf('cf.a.hook.h2', names)).toEqual(['cf.a.hook.h2']);
    expect(entriesOf('cf.a.hook.hx', names)).toEqual([]);
  });

  it('credits every entry a token is a strict prefix of, for a name built by concatenation', () => {
    expect(entriesOf('cf.a.fn.c', with_ref).toSorted()).toEqual(['cf.a.fn.c', 'cf.a.fn.c.ref.1', 'cf.a.fn.c.ref.2']);
  });
});

describe('use index', () => {
  it('marks a used hook with its site and exits, and tells artifacts from mere readers', () => {
    const got = index([
      { file: 'svc/module.toml', token: 'cf.page.hook.draw' },
      { file: 'tests/t.ts', token: 'cf.page.site.draw' },
    ]);
    expect([...got.get('cf.page.site.draw').users].toSorted()).toEqual(['svc', 'tests']);
    expect([...got.get('cf.page.site.draw').artifacts]).toEqual(['svc']);
    expect([...got.get('cf.page.site.draw_exit').users]).toEqual(['svc']);
  });

  it('gives every entry of a file with `generated` to that owner', () => {
    expect([...index([]).get('cf.param.data.row').artifacts]).toEqual(['core/rows']);
  });

  it('credits the children of a prefix token to the project that holds it', () => {
    const d = declarations([
      { file: 'f', text: '[[site]]\nname = "cf.q.site.s"\n[[site]]\nname = "cf.q.site.s.ref.1"\n' },
    ]);
    const got = buildIndex({ decls: d, hits: [{ file: 'p/a.rs', token: 'cf.q.site.s' }], ownerOf: owner });
    expect([...got.get('cf.q.site.s.ref.1').users]).toEqual(['p']);
  });

  it('is wide for an entry a file no project owns names, not for one nothing names', () => {
    const d = declarations([{ file: 'f', text: '[[data]]\nname = "cf.q.data.z"\n' }]);
    const wide = (hits, ownerOf) => isWide(buildIndex({ decls: d, hits, ownerOf }).get('cf.q.data.z'));
    expect(wide([], owner)).toBe(false);
    expect(wide([{ file: 'x/y', token: 'cf.q.data.z' }], () => undefined)).toBe(true);
    expect(
      wide(
        [
          { file: 'x/y', token: 'cf.q.data.z' },
          { file: 'p/a', token: 'cf.q.data.z' },
        ],
        (f) => (f === 'p/a' ? 'p' : undefined),
      ),
    ).toBe(true);
    expect(wide([{ file: 'p/a', token: 'cf.q.data.z' }], owner)).toBe(false);
    expect(isWide(undefined)).toBe(true);
  });

  it('leaves an entry that nothing names unsourced, and one named in an unowned file sourced without users', () => {
    const none = buildIndex({
      decls: declarations([{ file: 'f', text: '[[data]]\nname = "cf.q.data.z"\n' }]),
      hits: [],
      ownerOf: owner,
    });
    expect(none.get('cf.q.data.z')).toMatchObject({ sourced: false });
    const unowned = buildIndex({
      decls: declarations([{ file: 'f', text: '[[data]]\nname = "cf.q.data.z"\n' }]),
      hits: [{ file: 'x/y', token: 'cf.q.data.z' }],
      ownerOf: () => undefined,
    });
    expect(unowned.get('cf.q.data.z')).toMatchObject({ sourced: true });
    expect(unowned.get('cf.q.data.z').users.size).toBe(0);
  });

  it('unites two indexes', () => {
    const a = index([{ file: 'a/module.toml', token: 'cf.page.hook.draw' }]);
    const b = index([{ file: 'b/module.toml', token: 'cf.page.hook.draw' }]);
    expect([...unionIndex(a, b).get('cf.page.hook.draw').users].toSorted()).toEqual(['a', 'b']);
  });
});

describe('a service reached through a port entry', () => {
  const rec = (modules) => ({ files: ['t.device.test.ts'], modules });
  const proj = (name, root, modulesUnderTest, modules) => ({
    name,
    root,
    modulesUnderTest,
    targets: [`test-device--${DEVICES[0]}`],
    metadata: { runtimeAcceptance: [rec(modules)] },
  });
  const projects = [
    proj('core/services/m', 'services/m/dks', [], []),
    proj('loads', 'tests/a', ['core/services/m'], ['core/services/m']),
    proj('names-only', 'tests/b', ['core/services/m'], []),
  ];
  const select = () =>
    ownershipSelection(projects, {
      changed: ['ports/x-1.toml'],
      portEntries: () => ({ users: ['core/services/m'], wide: false }),
      deviceOf: () => DEVICES[0],
    }).tests.map((t) => t.project);

  it('selects the records that load it and name it, not those that only name it', () => {
    expect(select().toSorted()).toEqual(['core/services/m', 'loads']);
  });

  it('keeps a record whose load route cannot be told (no modules list)', () => {
    projects.push(proj('unknown', 'tests/c', ['core/services/m'], undefined));
    expect(select().toSorted()).toEqual(['core/services/m', 'loads', 'unknown']);
  });

  it('selects every device run of every device for a deleted declaration file', () => {
    const got = ownershipSelection(projects, { changed: ['ports/fw/input.toml'], portWide: () => true });
    expect(got.devices.toSorted()).toEqual([...DEVICES].toSorted());
  });
});
