// What "out of date" means on the Transfer page (`isOutOfDate`), over rows built by `mergeView` from a fake card and library.
import { E_CONTRACT, E_SVC_ABI } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { FakeHeaders } from '../src/modules/fake-headers.ts';
import { libraryModule } from '../src/modules/library-module.ts';
import { isOutOfDate, outOfDate } from '../src/modules/stale-modules.ts';
import { mergeView, uncompiledModule } from '../src/modules/dktransfer.ts';
import { fakeDkm } from '../src/target-ops/fake-store.ts';
import { outOfDateText } from '../src/transfer/pane-groups.ts';
import { deviceTags, localTags } from '../src/transfer/transfer-core.ts';

const DEVICE = 0x001f00;
const OLD = 0x001e00;

const headers = new FakeHeaders();
/** A card file of module `name`, built for `runtime`. */
const file = (name: string, runtime = DEVICE, salt = 0): Uint8Array => {
  const b = fakeDkm({ name, runtime });
  b[0x70] = salt;
  headers.add(b, { runtime });
  return b;
};
const source = (id: string) => uncompiledModule({ id, version: '1.0.0', group: 'Tools', needs: [], requires: [] });
const card = (path: string, bytes: Uint8Array, hash = 'h') => ({ path, size: bytes.length, hash });
const view = (
  library: Parameters<typeof mergeView>[1],
  files: Record<string, Uint8Array | null | undefined>,
  states: Parameters<typeof mergeView>[6] = [],
  installed?: ReadonlySet<string>,
) =>
  mergeView(
    headers,
    library,
    Object.entries(files).map(([path, bytes]) => card(path, bytes ?? new Uint8Array(1))),
    [],
    null,
    Object.fromEntries(Object.entries(files).flatMap(([p, b]) => (b ? [[p, { head: b }]] : []))),
    states,
    undefined,
    DEVICE,
    [],
    installed,
  );

const A = 'modules/tool/a-x.dkm';

test('a source module whose card file this runtime refuses is out of date; a current one is not', () => {
  const [old] = view([source('a/x')], { [A]: file('a/x', OLD) }).modules;
  expect(isOutOfDate(old!)).toBe(true);
  expect(old!.other_runtime).toContain('built for runtime');
  const [current] = view([source('a/x')], { [A]: file('a/x') }).modules;
  expect(isOutOfDate(current!)).toBe(false);
});

test('a built module of digikit whose bytes differ from the card file is out of date', async () => {
  const lib = (await libraryModule(headers, file('digikit/x', DEVICE, 1)))!;
  const [row] = view([lib], { 'modules/tool/digikit-x.dkm': file('digikit/x') }).modules;
  expect(row!.on_card).toBe('other version');
  expect(isOutOfDate(row!)).toBe(true);
});

test('the verdict of the last boot counts for a passing header (another service build), unless the file was installed since', () => {
  const states = [...refusedAtBoot].map((s) => ({ ...s, result: E_SVC_ABI }));
  const before = view([source('a/x')], { [A]: file('a/x') }, states);
  expect(before.modules.map(isOutOfDate)).toEqual([true]);
  const [installed] = view([source('a/x')], { [A]: file('a/x') }, states, new Set([A])).modules;
  expect(isOutOfDate(installed!)).toBe(false);
  expect(deviceTags(installed!)).toEqual([]);
  // a header this runtime refuses counts whatever was installed
  const [old] = view([source('a/x')], { [A]: file('a/x', OLD) }, states, new Set([A])).modules;
  expect(isOutOfDate(old!)).toBe(true);
});

test('a newer card file is not out of date while it loads; one that does not load counts', () => {
  const newer = (runtime: number) => {
    const b = file('a/x', runtime, runtime & 255);
    headers.add(b, { runtime, version: 0x020000 });
    return view([source('a/x')], { [A]: b });
  };
  expect(outOfDate(newer(DEVICE))).toMatchObject({ kept: 0 });
  expect(outOfDate(newer(OLD))).toMatchObject({ kept: 1 });
});

test('a library file that is old itself cannot replace anything, and says so', async () => {
  const lib = (await libraryModule(headers, file('a/x', OLD, 2)))!;
  const same = view([lib], { [A]: file('a/x', OLD, 2) });
  expect(outOfDate(same)).toMatchObject({ replace: [], kept: 1 });
  expect(localTags(same.modules[0]!)[0]!.title).toContain('The file in the Library is old');
  // over a current card file it is only a different build
  const current = view([lib], { [A]: file('a/x') }).modules[0]!;
  expect(isOutOfDate(current)).toBe(false);
});

const refusedAtBoot = [
  { index: 0, name: 'a-x.dkm', state: 'REFUSED', result: E_CONTRACT, detail: [0, 0] },
] as const satisfies Parameters<typeof mergeView>[6];

test('a header that is not read says nothing by itself; the verdict of the last boot counts then', () => {
  for (const bytes of [undefined, null]) {
    const v = view([source('a/x')], { [A]: bytes });
    expect([...v.modules, ...v.card_only].filter(isOutOfDate)).toEqual([]);
    expect(view([source('a/x')], { [A]: bytes }, [...refusedAtBoot]).card_only.map(isOutOfDate)).toEqual([true]);
  }
});

test('a card-only file is marked and counted, a second copy is not', () => {
  const v = view([source('a/x')], {
    [A]: file('a/x'),
    'modules/fx/a-x.dkm': file('a/x', OLD, 1),
    'modules/tool/gone.dkm': file('b/gone', OLD),
  });
  expect(v.card_only.map((r) => [r.card_path, isOutOfDate(r)])).toEqual([
    ['modules/fx/a-x.dkm', false],
    ['modules/tool/gone.dkm', true],
  ]);
  const old = outOfDate(v);
  expect(old.notInLibrary).toBe(1);
  expect(outOfDateText(old)).toBe('1 module is out of date. 1 is not in the Library.');
});

test('what the lists tag out of date is what the line counts; a loading build of another author only differs', async () => {
  const ids = ['digikit/x', 'a/y', 'a/z'];
  const library = await Promise.all(ids.map(async (id) => (await libraryModule(headers, file(id, DEVICE, 1)))!));
  const v = view(library, {
    'modules/tool/digikit-x.dkm': file('digikit/x'),
    'modules/tool/a-y.dkm': file('a/y'),
    'modules/tool/a-z.dkm': file('a/z', OLD),
  });
  for (const tags of [localTags, deviceTags]) {
    const tagged = v.modules.filter((r) => tags(r).some((t) => t.text === 'out of date')).map((r) => r.id);
    expect(tagged.toSorted()).toEqual(['a/z', 'digikit/x']);
    expect(tags(v.modules.find((r) => r.id === 'a/y')!).map((t) => t.text)).toContain('differs');
  }
  expect(outOfDateText(outOfDate(v))).toBe('2 modules are out of date.');
});
