// The boot selection (packages/workbench-core/src/transfer/boot-selection.ts): the three answers of a read, and the write that adds modules.
import { DkError, SEL_CEIL, type DkSession, type ModuleState } from '@digi/dk-session';
import { expect, test, vi } from 'vitest';
import {
  notLoadedText,
  addToSelection,
  planSelectionAdd,
  readBootSelection,
  selectionLostText,
} from '../src/transfer/boot-selection.ts';

const path = (name: string) => `modules/tool/${name}.dkm`;
const cardPaths = ['a', 'b', 'c', 'd', 'e'].map(path);
const five = ['a', 'b', 'c', 'd', 'e'].map((n) => `${n}.dkm`);
const known = { kind: 'known' as const, names: five };
const base = { selection: known, cardPaths, libraryPaths: [] as string[] };

test('all added modules are in the selection: nothing is written, whatever else is refused or missing', () => {
  expect(planSelectionAdd({ ...base, cardPaths: [], added: [path('a'), path('b')] })).toEqual({ kind: 'kept' });
});

test('a new module goes after all entries, also the refused ones', () => {
  expect(planSelectionAdd({ ...base, added: [path('a'), path('z')] })).toEqual({
    kind: 'write',
    paths: [...cardPaths, path('z')],
  });
});

test('a card with no selection gets the added modules only', () => {
  const r = planSelectionAdd({ ...base, selection: { kind: 'none' }, added: [path('a')] });
  expect(r).toEqual({ kind: 'write', paths: [path('a')] });
});

test('a selected file that is missing keeps its entry by the library path', () => {
  const r = planSelectionAdd({
    ...base,
    cardPaths: cardPaths.slice(0, 4),
    libraryPaths: [path('e')],
    added: [path('z')],
  });
  expect(r).toEqual({ kind: 'write', paths: [...cardPaths, path('z')] });
});

test.each([
  ['an unknown selection', { selection: { kind: 'unknown' as const, why: 'the device is in safe mode' } }, /safe mode/],
  ['a name with no path', { cardPaths: cardPaths.slice(0, 4) }, /e\.dkm is not on the card/],
  [
    'no room in the selection',
    {
      selection: { kind: 'known' as const, names: Array.from({ length: SEL_CEIL }, (_, i) => `n${i}.dkm`) },
      cardPaths: Array.from({ length: SEL_CEIL }, (_, i) => path(`n${i}`)),
    },
    new RegExp(`at most ${SEL_CEIL}`),
  ],
])('%s: it throws, so nothing is written', (_what, over, message) => {
  expect(() => planSelectionAdd({ ...base, ...over, added: [path('z')] })).toThrow(message);
});

test('a name with two card files: nothing is written, and both files are named', async () => {
  const twice = [...cardPaths, 'modules/a.dkm'];
  expect(planSelectionAdd({ ...base, cardPaths: twice, added: [path('z')] })).toEqual({
    kind: 'blocked',
    reason: 'Boot selection not changed: a.dkm is on the card twice: modules/tool/a.dkm, modules/a.dkm.',
  });
  const select = vi.fn(async () => {});
  const target = { ...session(false, () => five), list: async () => twice.map((p) => ({ path: p })), select };
  expect(await addToSelection(target as never, [path('z')])).toMatchObject({ kind: 'blocked' });
  expect(select).not.toHaveBeenCalled();
});

const session = (safe: boolean, loads: () => string[]) =>
  ({
    info: async () => ({ safe_mode: safe, caps: null }),
    loadStates: async () => loads().map((name) => ({ name })),
  }) as unknown as Pick<DkSession, 'info' | 'loadStates'>;

test('a read answers known, none or unknown, and unknown is never none', async () => {
  expect(await readBootSelection(session(false, () => five))).toEqual(known);
  expect(await readBootSelection(session(false, () => []))).toEqual({ kind: 'none' });
  expect(await readBootSelection(session(true, () => []))).toMatchObject({ kind: 'unknown' });
  const noPackage = () => {
    throw new DkError({ error: 'E_PROTO', kind: 'device', status: 'E_PROTO' });
  };
  expect(await readBootSelection(session(false, noPackage))).toMatchObject({ kind: 'unknown' });
});

test.each([
  ['in safe mode', session(true, () => []), /safe mode/],
  [
    'that does not answer',
    session(false, () => {
      throw new DkError({ error: 'no answer', kind: 'timeout' });
    }),
    /no answer/,
  ],
])('a target %s: nothing is written', async (_what, target, message) => {
  const select = vi.fn(async () => {});
  await expect(addToSelection({ ...target, list: async () => [], select }, [path('z')])).rejects.toThrow(message);
  expect(select).not.toHaveBeenCalled();
});

test('the entries that are gone at the end are named; nothing known before is nothing to compare', () => {
  expect(selectionLostText(known, known)).toBeUndefined();
  expect(selectionLostText(known, { kind: 'known', names: five.slice(2) })).toBe('No longer selected: a, b.');
  expect(selectionLostText(known, { kind: 'unknown', why: 'x' })).toBe('Boot selection not checked: x.');
  expect(selectionLostText({ kind: 'none' }, { kind: 'none' })).toBeUndefined();
});

test('a selected module that the boot did not load is named with its reason', () => {
  const state = (name: string, result: number): ModuleState => ({
    index: 0,
    name,
    result,
    state: result < 0 ? 'FAILED' : 'ACTIVE',
    detail: [0, 0],
  });
  expect(notLoadedText([state('a.dkm', 0), state('b.dkm', 1)])).toBeUndefined();
  expect(notLoadedText([state('a.dkm', 0), state('ascend.dkm', -78)])).toMatch(/^Not loaded: ascend \(.+\)\.$/);
});
