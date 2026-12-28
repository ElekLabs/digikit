// What "out of date" means on the Transfer page (`isOutOfDate`), over rows built by `mergeView` from a fake card and library.
import { E_CONTRACT } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { FakeHeaders } from '../src/modules/fake-headers.ts';
import { libraryModule } from '../src/modules/library-module.ts';
import { isOutOfDate, outOfDate } from '../src/modules/stale-modules.ts';
import { mergeView, uncompiledModule } from '../src/modules/dktransfer.ts';
import { fakeDkm } from '../src/target-ops/fake-store.ts';
import { outOfDateText } from '../src/transfer/pane-groups.ts';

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
) =>
  mergeView(
    headers,
    library,
    Object.entries(files).map(([path, bytes]) => card(path, bytes ?? new Uint8Array(1))),
    [],
    null,
    Object.fromEntries(Object.entries(files).filter(([, b]) => b !== undefined)) as Record<string, Uint8Array>,
    states,
    undefined,
    DEVICE,
  );

const A = 'modules/tool/a-x.dkm';

test('a source module whose card file this runtime refuses is out of date; a current one is not', () => {
  const [old] = view([source('a/x')], { [A]: file('a/x', OLD) }).modules;
  expect(isOutOfDate(old!)).toBe(true);
  expect(old!.other_runtime).toContain('built for runtime');
  const [current] = view([source('a/x')], { [A]: file('a/x') }).modules;
  expect(isOutOfDate(current!)).toBe(false);
});

test('a built library module whose bytes differ from the card file is out of date', async () => {
  const lib = (await libraryModule(headers, file('a/x', DEVICE, 1)))!;
  const [row] = view([lib], { [A]: file('a/x') }).modules;
  expect(row!.on_card).toBe('other version');
  expect(isOutOfDate(row!)).toBe(true);
});

test('the verdict of the last boot counts too', () => {
  const [row] = view([source('a/x')], { [A]: file('a/x') }, [
    { index: 0, name: 'a-x.dkm', state: 'REFUSED', result: E_CONTRACT, detail: [0, 0] },
  ]).modules;
  expect(isOutOfDate(row!)).toBe(true);
});

test('a header that is not read, or could not be read, says nothing', () => {
  for (const bytes of [undefined, null]) {
    const v = view([source('a/x')], { [A]: bytes });
    expect([...v.modules, ...v.card_only].filter(isOutOfDate)).toEqual([]);
  }
});

test('a card-only file and a second copy are marked, and Replace selects neither', () => {
  const v = view([source('a/x')], {
    [A]: file('a/x'),
    'modules/fx/a-x.dkm': file('a/x', OLD, 1),
    'modules/tool/gone.dkm': file('b/gone', OLD),
  });
  expect(v.card_only.map(isOutOfDate)).toEqual([true, true]);
  const old = outOfDate(v);
  expect(old.replace).toEqual([]);
  expect(old.notInLibrary).toBe(1);
  expect(outOfDateText(old)).toBe('1 module is out of date. 1 is not in the Library.');
});
