import { expect, test } from 'vitest';
import type { FirmwarePage } from '@digi/workbench-core/host/firmware-index.ts';
import { PAGE_ROWS, ResultPages } from '../../src/firmware/explore/result-pages';

/** A list of `total` parameters; `revision` names the database that answers. */
function list(total = 250) {
  const asked: number[] = [];
  const state = { revision: 'one', held: [] as (() => void)[], hold: false };
  const ask = async (offset: number, limit: number): Promise<FirmwarePage> => {
    asked.push(offset);
    const revision = state.revision;
    if (state.hold) await new Promise<void>((release) => state.held.push(release));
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

test('an answer from before the restart is dropped', async () => {
  const { pages, state, id } = list();
  await pages.load(0, 1);
  state.hold = true;
  const old = pages.load(100, 101);
  state.revision = 'two';
  const next = pages.load(200, 201);
  state.held[1]!();
  await next;
  state.held[0]!();
  await old;
  expect([pages.head()?.revision, id(100), id(200)]).toEqual(['two', undefined, 'two 200']);
});
