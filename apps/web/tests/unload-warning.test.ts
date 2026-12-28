// The site's question before the page is left (apps/web unload-warning.ts): the listener is there only while asked for.
import { expect, test, vi } from 'vitest';
import { createUnloadWarning } from '../src/firmware/unload-warning.ts';

test('beforeunload is listened to only while a warning stands', () => {
  const page = new EventTarget();
  const warning = createUnloadWarning(page);
  const leave = () => {
    const event = new Event('beforeunload', { cancelable: true });
    page.dispatchEvent(event);
    return event.defaultPrevented;
  };
  const added = vi.spyOn(page, 'addEventListener');
  expect(leave()).toBe(false);
  warning.set(true);
  warning.set(true);
  expect(leave()).toBe(true);
  expect(new Set(added.mock.calls.map(([, listener]) => listener)).size).toBe(1);
  warning.set(false);
  expect(leave()).toBe(false);
});
