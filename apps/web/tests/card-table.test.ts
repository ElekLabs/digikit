// What Install, live Load, delete, update and the card listing do with each card of the table (support/card-table.ts). card-table.log is the record of
// it: a change of what any of them writes, renames, deletes, selects or reports shows as a change of that file. Each operation is also run twice
// and, after a stop at each change, again.
import { afterAll, beforeAll, expect, test, vi } from 'vitest';
import { BUSY_WAIT_MS } from '@digi/dk-session';
import { OPERATIONS, ONE, ROWS, counted, deviceOf, listing, run, type CardRow } from './support/card-table.ts';
import { needing, service } from './support/dkm.ts';

// a busy answer is asked again after a real wait (2 s in all per request): shortened, the record is the same
beforeAll(() => {
  const real = globalThis.setTimeout;
  vi.spyOn(globalThis, 'setTimeout').mockImplementation((done: () => void, ms?: number) =>
    real(done, ms === BUSY_WAIT_MS ? 0 : ms),
  );
});
afterAll(() => vi.restoreAllMocks());

/** Each test runs an operation over the whole table: some seconds of work, more on a loaded machine. A hang guard. */
const WHOLE_TABLE = { timeout: 60_000 };

test('the record of each operation over each card', WHOLE_TABLE, async () => {
  const lines: string[] = [];
  for (const row of ROWS) {
    lines.push(`# ${row.name}`, '## listing', ...(await listing(deviceOf(row), row)));
    for (const operation of Object.keys(OPERATIONS)) {
      const dev = deviceOf(row);
      lines.push(`## ${operation}`, ...(await run(dev, row, operation)));
    }
  }
  await expect(`${lines.join('\n')}\n`).toMatchFileSnapshot('card-table.log');
});

test('the out-of-date line counts what the card step writes, and counts nothing after it', WHOLE_TABLE, async () => {
  const wrong: string[] = [];
  for (const row of ROWS) {
    const dev = deviceOf(row);
    // a file that the device does not give now leaves the card unread: the page counts nothing until it has it
    if (row.busy) continue;
    const line = await counted(dev, row);
    const out = await run(dev, row, 'current package');
    // a run that failed or waits for an open update says so itself
    const result = out.at(-1)!;
    if (result.startsWith('error') || result.includes('"waiting"')) continue;
    const written = (JSON.parse(result.slice('result '.length)) as { written: string[] }).written.length;
    const after = await counted(dev, row);
    if (line !== written || after !== 0) wrong.push(`${row.name}: line ${line}, written ${written}, after ${after}`);
  }
  expect(wrong).toEqual([]);
});

test('a delete that stopped leaves its service, and the next Install removes it', async () => {
  const row: CardRow = {
    name: 'delete stopped',
    files: { [ONE]: needing('em/one', ['old']), 'services/old.dks': service('old').bytes },
  };
  const dev = deviceOf(row);
  dev.stopAfter = 1;
  await run(dev, row, 'delete');
  dev.stopAfter = Infinity;
  expect((await run(dev, row, 'delete')).at(-1)).toContain('not on the card');
  expect(dev.files.has('services/old.dks')).toBe(true);
  await run(dev, row, 'install');
  expect(dev.files.has('services/old.dks')).toBe(false);
});

test('a card too full to note a move: nothing changes, twice, and the user reads that room is missing', async () => {
  const row = ROWS.find((r) => r.full)!;
  for (const operation of ['install', 'current package', 'flash']) {
    const dev = deviceOf(row);
    const before = [dev.state(), [...dev.files]];
    for (let i = 0; i < 2; i++) {
      expect((await run(dev, row, operation)).join('\n')).toContain('Not enough card space to move the module files.');
      expect([dev.state(), [...dev.files]]).toEqual(before);
    }
  }
});

/** Where an operation today does not end as one run does. Each is a known fault, and the line says which. */
const KNOWN: Record<string, string> = {};

/** What is wrong with running `operation` twice, or with a stop after any change and then again. */
async function unsteady(row: CardRow, operation: string): Promise<string[]> {
  const wrong: string[] = [];
  const whole = deviceOf(row);
  await run(whole, row, operation);
  const changes = whole.changed.length;
  const end = JSON.stringify(whole.state());
  await run(whole, row, operation);
  if (whole.changed.length !== changes) wrong.push(`a second run does: ${whole.changed.slice(changes).join('; ')}`);
  for (let stop = 1; stop <= changes; stop++) {
    const dev = deviceOf(row);
    dev.stopAfter = stop;
    await run(dev, row, operation);
    dev.stopAfter = Infinity;
    await run(dev, row, operation);
    if (JSON.stringify(dev.state()) !== end) wrong.push(`stopped after change ${stop}: another end state`);
  }
  return wrong;
}

test.each(Object.keys(OPERATIONS))(
  '%s: a second run changes nothing; a run stopped after any change ends the same',
  WHOLE_TABLE,
  async (operation) => {
    const found: Record<string, string[]> = {};
    for (const row of ROWS) {
      const wrong = await unsteady(row, operation);
      if (wrong.length) found[`${operation}: ${row.name}`] = wrong;
    }
    const known = Object.keys(KNOWN).filter((k) => k.startsWith(`${operation}: `));
    expect(Object.keys(found), JSON.stringify(found, null, 1)).toEqual(known);
  },
);
