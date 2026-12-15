// The browser console as a sink of the log: warnings and errors as written, nothing less serious.
import { expect, test, vi } from 'vitest';
import { logToConsole } from '../src/log/console-sink.ts';
import { LogStore } from '../src/log/log-store.ts';

test('warnings go to console.warn and errors to console.error, with the detail; info goes nowhere; it stops when told', () => {
  const store = new LogStore();
  const out = { warn: vi.fn(), error: vi.fn() };
  const stop = logToConsole(store, out);
  store.write({ source: 'transfer', level: 'info', text: 'i' });
  store.write({ source: 'transfer', level: 'warn', text: 'w' });
  store.write({ source: 'transfer', level: 'error', text: 'e', detail: 'more' });
  expect(out.warn.mock.calls).toEqual([['[transfer] w']]);
  expect(out.error.mock.calls).toEqual([['[transfer] e', 'more']]);
  stop();
  store.write({ source: 'transfer', level: 'error', text: 'late' });
  expect(out.error).toHaveBeenCalledTimes(1);
});
