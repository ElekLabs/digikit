import { expect, test } from 'vitest';
import type { FirmwarePage } from '@digi/workbench-core/host/firmware-index.ts';
import { PAGE_ROWS, ResultPages } from '../../src/firmware/explore/result-pages';

/** A list of `total` parameters; `revision` names the database that answers. */
function list(total = 1000) {
  const asked: number[] = [];
  const state = { revision: 'one', held: [] as (() => void)[], hold: false, fail: false, bad: [] as number[] };
  const ask = async (offset: number, limit: number): Promise<FirmwarePage> => {
    asked.push(offset);
    const revision = state.revision;
    if (state.hold) await new Promise<void>((release) => state.held.push(release));
    if (state.fail || state.bad.includes(offset)) throw new Error('gone');
    const rows = Array.from({ length: Math.max(0, Math.min(limit, total - offset)) }, (_, i) => ({
      kind: 'parameter' as const,
      id: `${revision} ${offset + i}`,
      page: 'Demo',
      name: 'Demo',
      scope: 'track',
    }));
    return { revision, offset, rows, sections: [], via: null, databases: [] };
  };
  const pages = new ResultPages(ask);
  const id = (index: number) => {
    const row = pages.row(index);
    return row?.kind === 'parameter' ? row.id : undefined;
  };
  return { pages, asked, state, id };
}

test('asks once for each page of the rows that are wanted', async () => {
  const { pages, asked, id } = list();
  await pages.load(0, 1);
  await pages.load(90, 110);
  await pages.load(95, 105);
  expect(asked).toEqual([0, PAGE_ROWS]);
  expect([id(0), id(105), id(200)]).toEqual(['one 0', 'one 105', undefined]);
});

test('one request is out at a time, and after it only what is wanted by then', async () => {
  const { pages, asked, state, id } = list();
  state.hold = true;
  const all = pages.load(0, 1);
  void pages.load(300, 310);
  void pages.load(600, 610);
  void pages.load(900, 910);
  expect(asked).toEqual([0]);
  state.hold = false;
  state.held[0]!();
  await all;
  expect(asked).toEqual([0, 900]);
  expect([id(300), id(900)]).toEqual([undefined, 'one 900']);
});

test('a page of a replaced database starts the list again', async () => {
  const { pages, asked, state, id } = list();
  await pages.load(0, 1);
  state.revision = 'two';
  await pages.load(200, 210);
  expect([id(0), id(200)]).toEqual([undefined, 'two 200']);
  await pages.load(0, 1);
  expect(id(0)).toBe('two 0');
  expect(asked).toEqual([0, 200, 0]);
});

test('a page that fails does not hold up what is wanted after it', async () => {
  const { pages, asked, state, id } = list();
  state.hold = true;
  state.bad = [0];
  const loading = pages.load(0, 1);
  void pages.load(90, 110);
  state.hold = false;
  state.held[0]!();
  await expect(loading).rejects.toThrow('gone');
  expect(asked).toEqual([0, PAGE_ROWS]);
  expect(id(105)).toBe('one 105');
});

test('the failure stays while a wanted page is missing, until it is asked again', async () => {
  const { pages, asked, state, id } = list();
  state.bad = [0];
  await expect(pages.load(0, 1)).rejects.toThrow('gone');
  // a small scroll keeps the page wanted
  await pages.load(0, 10);
  expect(pages.failure()).toBeInstanceOf(Error);
  expect(asked).toEqual([0]);
  state.bad = [];
  await pages.retry();
  expect([pages.failure(), id(0)]).toEqual([undefined, 'one 0']);
});

test('a page that failed is asked again when its rows are wanted anew', async () => {
  const { pages, asked, state, id } = list();
  state.fail = true;
  await expect(pages.load(0, 1)).rejects.toThrow('gone');
  state.fail = false;
  // still on screen: not in a loop
  await pages.load(0, 1);
  expect(asked).toEqual([0]);
  await pages.load(500, 501);
  await pages.load(0, 1);
  expect(asked).toEqual([0, 500, 0]);
  expect(id(0)).toBe('one 0');
});
