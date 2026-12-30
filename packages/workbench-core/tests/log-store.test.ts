// The log store: what it keeps, what a query shows, and what a subscriber is told.
import { expect, test } from 'vitest';
import { LogStore } from '../src/log/log-store.ts';
import type { LogInput } from '../src/log/log-entry.ts';

const input = (over: Partial<LogInput> = {}): LogInput => ({ source: 'transfer', level: 'info', text: 'x', ...over });

test('writes keep their order and get growing ids, also after a clear', () => {
  const store = new LogStore(() => 7);
  store.write(input({ text: 'a' }));
  store.writeMany([input({ text: 'b' }), input({ text: 'c' })]);
  expect(store.entries().map((e) => [e.id, e.text, e.at])).toEqual([
    [1, 'a', 7],
    [2, 'b', 7],
    [3, 'c', 7],
  ]);
  store.clear();
  expect(store.entries()).toEqual([]);
  store.write(input());
  expect(store.entries()[0]!.id).toBe(4);
});

test('a query shows the entries of a source at a level or above, and of one operation', () => {
  const store = new LogStore();
  store.writeMany([
    input({ text: 'info', level: 'info', op: '1' }),
    input({ text: 'warn', level: 'warn', op: '1' }),
    input({ text: 'error', level: 'error', op: '1' }),
    input({ text: 'other op', level: 'error', op: '2' }),
    input({ text: 'other source', level: 'error', source: 'card', op: '1' }),
  ]);
  const texts = (filter: Parameters<LogStore['query']>[0]) => store.query(filter).map((e) => e.text);
  expect(texts({ source: 'transfer', level: 'warn', op: '1' })).toEqual(['warn', 'error']);
  expect(texts({ source: 'transfer', level: 'error' })).toEqual(['error', 'other op']);
  expect(texts({ source: 'all', level: 'debug' })).toHaveLength(5);
  expect(texts({ source: 'card', level: 'info' })).toEqual(['other source']);
});

test('a subscriber hears each write once, with the stored entries, until it stops', () => {
  const store = new LogStore();
  const heard: string[][] = [];
  const stop = store.subscribe((added) => heard.push(added.map((e) => `${e.id}:${e.text}`)));
  store.write(input({ text: 'a' }));
  store.writeMany([input({ text: 'b' }), input({ text: 'c' })]);
  stop();
  store.write(input({ text: 'd' }));
  expect(heard).toEqual([['1:a'], ['2:b', '3:c']]);
});

test('errors after a seen id are counted', () => {
  const store = new LogStore();
  store.writeMany([input({ level: 'error' }), input({ level: 'warn' }), input({ level: 'error' })]);
  expect(store.unseenErrors(0)).toBe(2);
  expect(store.unseenErrors(store.lastId())).toBe(0);
});
