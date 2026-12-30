// The page's leaving (host/page-leave.ts).
import { expect, test, vi } from 'vitest';
import { createPageLeave } from '../src/host/page-leave.ts';

const asked = (page: EventTarget) => {
  const event = new Event('beforeunload', { cancelable: true });
  page.dispatchEvent(event);
  return event.defaultPrevented;
};

test('a registration listens until it is taken back', () => {
  const page = new EventTarget();
  const left = vi.fn();
  const off = createPageLeave(() => page)({ left, asks: true });
  page.dispatchEvent(new Event('pagehide'));
  expect(left).toHaveBeenCalledOnce();
  expect(asked(page)).toBe(true);
  off();
  page.dispatchEvent(new Event('pagehide'));
  expect(left).toHaveBeenCalledOnce();
  expect(asked(page)).toBe(false);
});
