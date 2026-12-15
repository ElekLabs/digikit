// The entries an operation keeps for its result: the log's own warnings and errors of that operation, until it is dismissed or the next begins.
import { expect, test } from 'vitest';
import { LogStore } from '../src/log/log-store.ts';
import { OperationLog } from '../src/log/operation-log.ts';
import type { LogInput } from '../src/log/log-entry.ts';

const input = (over: Partial<LogInput> = {}): LogInput => ({
  source: 'transfer',
  level: 'warn',
  text: 'w',
  op: '1',
  ...over,
});

test('it keeps the same entry objects the log stores, of its operation and source, at warning level or above', () => {
  const store = new LogStore();
  const op = new OperationLog(store, 'transfer');
  op.begin(1);
  store.writeMany([
    input({ text: 'warn' }),
    input({ text: 'info', level: 'info' }),
    input({ text: 'other op', op: '2' }),
    input({ text: 'other source', source: 'card' }),
    input({ text: 'error', level: 'error' }),
  ]);
  expect(op.entries().map((e) => e.text)).toEqual(['warn', 'error']);
  expect(op.entries()[0]).toBe(store.entries()[0]);
});

test('the next operation replaces the entries, and a dismissal drops them', () => {
  const store = new LogStore();
  const op = new OperationLog(store, 'transfer');
  op.begin(1);
  store.write(input());
  op.begin(2);
  expect(op.entries()).toEqual([]);
  store.write(input({ op: '1' }));
  expect(op.entries()).toEqual([]);
  store.write(input({ op: '2', text: 'second' }));
  expect(op.entries().map((e) => e.text)).toEqual(['second']);
  op.dismiss();
  expect(op.entries()).toEqual([]);
});

test("the log's Clear and its cap leave what it kept", () => {
  const store = new LogStore();
  const op = new OperationLog(store, 'transfer');
  op.begin(1);
  store.write(input({ text: 'kept' }));
  for (let i = 0; i < 600; i++) store.write(input({ source: 'app', level: 'info', op: undefined }));
  expect(store.entries().some((e) => e.text === 'kept')).toBe(false);
  expect(op.entries().map((e) => e.text)).toEqual(['kept']);
  store.clear();
  expect(op.entries().map((e) => e.text)).toEqual(['kept']);
});
