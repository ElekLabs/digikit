// The TIA decision (tools/nx/tia) over fakes: what a change reaches in the coverage map, and what the map cannot vouch for.
import { describe, expect, it } from 'vitest';
import { hitLines, parseDiff } from '../tia/diff-parse.ts';
import { executedFanOut } from '../tia/fanout.ts';
import { decide, markDerived } from '../tia/select.ts';
import { runShadow } from '../tia/shadow.ts';
import { typeOnlyChange } from '../tia/type-strip.ts';
import { wideClassOf } from '../tia/wide-class.ts';

const entry = (stem, files, extra = {}) => ({
  test: `${stem} a case`,
  device: 'dn2',
  commit: 'c1',
  files: Object.fromEntries(Object.entries(files).map(([f, lines]) => [f, { sha256: `h:${f}`, lines }])),
  ...extra,
});
const id = (stem, dev = 'dn2') => `p:test-device--${stem}--${dev}`;
const change = (path, extra = {}) => ({ path, oldPath: path, status: 'M', hunks: [{ start: 10, count: 1 }], ...extra });

/** `now`: the hash of each file at head; a file with no entry is absent. */
const run = ({ selected, entries, changes, now = {}, universe = [], ancestor = () => true, basic = [] }) =>
  decide({
    selected,
    universe,
    basic,
    entries,
    changes,
    hashAt: (f) => (f in now ? now[f] : `h:${f}`),
    isAncestor: ancestor,
    wideClass: wideClassOf,
    hitLines,
  });
const verdict = (r, stem) => r.runs.find((x) => x.id === id(stem));

describe('decide: the map says a test cannot reach the change', () => {
  const entries = [entry('a', { 'x.c': [10, 11] }), entry('b', { 'y.c': [3] })];
  it('skips a run whose map covers none of the changed files and keeps the one that does', () => {
    const r = run({
      selected: [
        { id: id('a'), why: [{ rule: 'owner', file: 'x.c' }] },
        { id: id('b'), why: [{ rule: 'owner', file: 'x.c' }] },
      ],
      entries,
      changes: [change('x.c')],
      now: { 'x.c': 'new' },
    });
    expect(r.keep).toEqual([id('a')]);
    expect(r.skip).toEqual([id('b')]);
    expect(verdict(r, 'a').reasons[0]).toMatchObject({ kind: 'changed', file: 'x.c', lines: [10], lineLevel: true });
  });
  it('knows a changed line the test never ran (line level) apart from file level', () => {
    const r = run({
      selected: [{ id: id('a') }],
      entries,
      changes: [change('x.c', { hunks: [{ start: 50, count: 2 }] })],
      now: { 'x.c': 'new' },
    });
    expect(r.keep).toEqual([id('a')]);
    expect(r.lineSkip).toEqual([id('a')]);
  });
  it('treats an insertion as touching the lines around it', () => {
    expect(hitLines([10, 11, 12], [{ start: 11, count: 0 }])).toEqual([11, 12]);
  });
});

describe('decide: what the map cannot vouch for is kept', () => {
  const entries = [entry('a', { 'x.c': [10] })];
  const sel = (why = [{ rule: 'owner', file: 'x.c' }]) => [{ id: id('a'), why }];
  it('keeps the basic device check', () => {
    const r = run({ selected: [{ id: id('z') }], basic: [id('z')], entries, changes: [change('q.c')] });
    expect(r.keep).toEqual([id('z')]);
  });
  it('keeps a run with no map, an incomplete map, a stale commit and the Syntakt', () => {
    const r = run({
      selected: [{ id: id('none') }, { id: id('inc') }, { id: id('old') }, { id: id('s', 'st') }],
      entries: [
        entry('inc', { 'x.c': [1] }, { incomplete: ['runtime-1'] }),
        entry('old', { 'x.c': [1] }, { commit: 'gone' }),
      ],
      ancestor: (c) => c !== 'gone',
      changes: [change('q.c')],
    });
    expect(r.skip).toEqual([]);
    expect(r.runs.map((x) => x.reasons[0].kind)).toEqual(['no-map', 'incomplete', 'stale-commit', 'st-unverified']);
  });
  it('keeps the runs selected for a header, data or generated file and narrows the others', () => {
    const r = run({
      selected: [
        { id: id('a'), why: [{ rule: 'owner', file: 'inc/a.h' }] },
        { id: id('b'), why: [{ rule: 'owner', file: 'x.c' }] },
      ],
      entries: [...entries, entry('b', { 'y.c': [1] })],
      changes: [change('inc/a.h'), change('x.c')],
      now: { 'x.c': 'new' },
    });
    expect(r.keep).toEqual([id('a')]);
    expect(r.skip).toEqual([id('b')]);
    expect(r.wide).toEqual([{ file: 'inc/a.h', class: 'header' }]);
    expect(wideClassOf('ports/dn2-1.12/x.toml')).toBe('data');
    expect(wideClassOf('services/x/src/lib.rs')).toBeUndefined();
  });
  it('keeps a run selected for a file no map knows, and for a new file', () => {
    const r = run({
      selected: [
        { id: id('a'), why: [{ rule: 'imports', file: 'helper.ts' }] },
        { id: id('a'), why: [{ rule: 'owner', file: 'fresh.c' }] },
      ],
      entries,
      changes: [change('helper.ts'), change('fresh.c', { status: 'A', oldPath: 'fresh.c', hunks: undefined })],
    });
    expect(r.runs.map((x) => x.reasons.map((y) => y.kind))).toEqual([['unmapped'], ['new-file']]);
  });
  it('keeps a run selected with no file to judge by', () => {
    const r = run({ selected: [{ id: id('a'), why: [{ rule: 'affected' }] }], entries, changes: [change('q.c')] });
    expect(r.runs[0].reasons).toEqual([{ kind: 'selection-reason', rule: 'affected' }]);
  });
  it('keeps a run whose map file changed before the base (hash differs, no change in the diff)', () => {
    const r = run({ selected: sel(), entries, changes: [change('q.c')], now: { 'x.c': 'older-edit' } });
    expect(verdict(r, 'a').reasons[0]).toMatchObject({ kind: 'stale', file: 'x.c' });
  });
});

describe('decide: renames, deletions and type-only changes', () => {
  const entries = [entry('a', { 'old.c': [4] })];
  it('selects the tests of a renamed file by its old path', () => {
    const r = run({
      selected: [{ id: id('a') }],
      entries,
      changes: [{ path: 'new.c', oldPath: 'old.c', status: 'R', hunks: undefined }],
      now: { 'old.c': undefined },
    });
    expect(verdict(r, 'a').reasons[0]).toMatchObject({
      kind: 'changed',
      file: 'old.c',
      status: 'R',
      lineLevel: undefined,
    });
  });
  it('selects the tests of a deleted file', () => {
    const r = run({
      selected: [{ id: id('a') }],
      entries,
      changes: [{ path: 'old.c', oldPath: 'old.c', status: 'D', hunks: [{ start: 1, count: 9 }] }],
      now: { 'old.c': undefined },
    });
    expect(r.keep).toEqual([id('a')]);
  });
  it('does not count a type-only change as a changed file', () => {
    const r = run({
      selected: [{ id: id('a'), why: [{ rule: 'imports', file: 'helper.ts' }] }],
      entries,
      changes: [change('helper.ts', { typeOnly: true })],
    });
    expect(r.skip).toEqual([id('a')]);
  });
});

describe('decide: a rebuilt committed object comes with its source change', () => {
  const entries = [entry('a', { 'mod/src/x.c': [10] }), entry('b', { 'mod/src/y.c': [3] })];
  const sidecar = change('mod/build/ui.dko.prov.json', { hunks: undefined });
  const selected = [
    {
      id: id('a'),
      why: [
        { rule: 'owner', file: 'mod/src/x.c' },
        { rule: 'owner', file: 'mod/build/ui.dko.prov.json' },
      ],
    },
    { id: id('b'), why: [{ rule: 'owner', file: 'mod/build/ui.dko.prov.json' }] },
  ];
  it('narrows by the source lines and does not treat the sidecar as unmapped', () => {
    const r = run({ selected, entries, changes: [change('mod/src/x.c'), sidecar], now: { 'mod/src/x.c': 'new' } });
    expect(r.keep).toEqual([id('a')]);
    expect(r.skip).toEqual([id('b')]);
  });
  it('keeps the runs picked for a sidecar that changed with no source of its module', () => {
    const r = run({ selected, entries, changes: [change('other/src/z.c'), sidecar] });
    expect(r.keep).toEqual([id('a'), id('b')]);
    expect(r.runs[1].reasons[0]).toMatchObject({ kind: 'unmapped', file: 'mod/build/ui.dko.prov.json' });
  });
  it('marks only the sidecars a source change of the same module explains', () => {
    const out = markDerived([change('mod/src/x.c'), sidecar, change('b/build/q.dko.prov.json')]);
    expect(out.map((c) => c.derived)).toEqual([undefined, ['mod/src/x.c'], undefined]);
  });
});

describe('decide: runs the map adds', () => {
  it('lists a run outside the selection whose map reaches the change', () => {
    const entries = [entry('a', { 'x.c': [10] }), entry('b', { 'y.c': [1] })];
    const args = {
      selected: [],
      universe: [id('a'), id('b')],
      entries,
      changes: [change('x.c')],
      now: { 'x.c': 'new' },
    };
    expect(run(args).add.map((a) => a.id)).toEqual([id('a')]);
  });
});

describe('wide classes', () => {
  it('names boot code and generated tables', () => {
    expect(wideClassOf('runtime/core/link/layout.ld')).toBe('boot');
    expect(wideClassOf('modules/tool/x/workbench/gen/table.c')).toBe('generated');
  });
});

describe('typeOnlyChange', () => {
  it('ignores types, comments and whitespace', () => {
    expect(typeOnlyChange('const a: number = f(1); // x\n', 'const a = f(1);')).toBe(true);
    expect(typeOnlyChange('function f(x: string) { return x }', 'function f(x: string | null) {\n  return x\n}')).toBe(
      true,
    );
  });
  it('sees a changed value, string, regex or template', () => {
    expect(typeOnlyChange('const a: number = 1;', 'const a: number = 2;')).toBe(false);
    expect(typeOnlyChange("const a = 'x // y';", "const a = 'x // z';")).toBe(false);
    expect(typeOnlyChange('const r = /a\\/\\/b/;', 'const r = /a\\/\\/c/;')).toBe(false);
    expect(typeOnlyChange('const a = `x${1}`;', 'const a = `x${2}`;')).toBe(false);
  });
  it('counts a file the strip refuses as changed', () => {
    expect(typeOnlyChange('enum E { A }', 'enum E { A } // c')).toBe(false);
  });
});

describe('parseDiff', () => {
  const text = [
    'diff --git a/a.c b/a.c',
    '--- a/a.c',
    '+++ b/a.c',
    '@@ -3,2 +3,4 @@',
    '@@ -20 +22 @@',
    'diff --git a/old name.c b/new name.c',
    'similarity index 100%',
    'rename from old name.c',
    'rename to new name.c',
    'diff --git a/gone.c b/gone.c',
    'deleted file mode 100644',
    '--- a/gone.c',
    '+++ /dev/null',
    '@@ -1,5 +0,0 @@',
  ].join('\n');
  it('reads status, old and new paths and old-side hunks', () => {
    expect(parseDiff(text)).toEqual([
      {
        path: 'a.c',
        oldPath: 'a.c',
        status: 'M',
        hunks: [
          { start: 3, count: 2 },
          { start: 20, count: 1 },
        ],
      },
      { path: 'new name.c', oldPath: 'old name.c', status: 'R' },
      { path: 'gone.c', oldPath: 'gone.c', status: 'D', hunks: [{ start: 1, count: 5 }] },
    ]);
  });
});

describe('runShadow', () => {
  const ok = {
    status: 'ok',
    base: 'a'.repeat(12),
    head: 'b'.repeat(12),
    maps: 1,
    incomplete: 0,
    changed: 1,
    typeOnly: [],
    wide: [],
    runs: [],
    skip: [],
    keep: [],
    add: [{ id: 'p:test-device--x--dn2', reasons: [] }],
    lineSkip: [],
  };
  it('prints the line and records the result even when the selection has no device run', () => {
    const lines = [];
    const rec = runShadow({ root: '/r', record: { deviceRuns: [] }, select: () => ok, log: (l) => lines.push(l) });
    expect(lines[0]).toContain('of 0 device runs it would skip 0');
    expect(lines[0]).toContain('add 1');
    expect(rec.status).toBe('ok');
  });
  it('reports a failure loudly, records it and does not throw', () => {
    const lines = [];
    const rec = runShadow({
      root: '/r',
      record: { deviceRuns: [] },
      select: () => {
        throw new Error('git broke');
      },
      log: (l) => lines.push(l),
    });
    expect(lines[0]).toContain('FAILED: git broke');
    expect(rec).toEqual({ mode: 'shadow', status: 'error', error: 'git broke' });
  });
});

describe('executedFanOut', () => {
  it('treats a coverage entry without lines as no lines, and keeps its run known', () => {
    const e = {
      test: 'menu a case',
      device: 'dn2',
      commit: 'c1',
      files: { 'a.rs': { sha256: 'h' }, 'b.rs': { sha256: 'h', lines: [3] } },
    };
    const { byFile, runs } = executedFanOut([e]);
    expect([...byFile.keys()]).toEqual(['b.rs']);
    expect([...runs]).toEqual(['dn2/menu']);
  });
});
