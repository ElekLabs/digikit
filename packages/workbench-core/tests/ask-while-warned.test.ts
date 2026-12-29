// The site's adapter of "may the app close now?" (jobs/ask-while-warned.ts).
import { createRoot, createSignal } from 'solid-js';
import { expect, test } from 'vitest';
import { createPageLeave } from '../src/host/page-leave.ts';
import { askWhileWarned } from '../src/jobs/ask-while-warned.ts';
import type { CloseWarning } from '../src/jobs/jobs-core.ts';

const asked = (page: EventTarget) => {
  const event = new Event('beforeunload', { cancelable: true });
  page.dispatchEvent(event);
  return event.defaultPrevented;
};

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
