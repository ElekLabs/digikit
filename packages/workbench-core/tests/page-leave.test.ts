// The page's leaving (firmware/page-leave.ts) and the site's adapter of "may the app close now?" over it (jobs/close-guard.ts).
import { createRoot, createSignal } from 'solid-js';
import { expect, test, vi } from 'vitest';
import { createPageLeave } from '../src/firmware/page-leave.ts';
import { askWhileWarned } from '../src/jobs/close-guard.ts';
import type { CloseWarning } from '../src/jobs/jobs-core.ts';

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

test('leaving asks only while a job warns', () => {
  const page = new EventTarget();
  const [warning, setWarning] = createSignal<CloseWarning | undefined>();
  const dispose = createRoot((end) => {
    askWhileWarned(
      { warning },
      createPageLeave(() => page),
    );
    return end;
  });
  expect(asked(page)).toBe(false);
  setWarning({ message: 'Sending', stay: 'Keep' });
  expect(asked(page)).toBe(true);
  setWarning(undefined);
  expect(asked(page)).toBe(false);
  setWarning({ message: 'Installing', stay: 'Keep' });
  dispose();
  expect(asked(page)).toBe(false);
});
