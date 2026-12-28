import { createRoot, createSignal } from 'solid-js';
import { expect, test, vi } from 'vitest';
import { createNotices } from '../src/notices/notices';
import { createSessionView } from '../src/session/view';

test('a start the setting made cold offers to turn it on until it is on', async () => {
  const turnOn = { label: 'Turn on', run: vi.fn() };
  const [restoreOn, setRestoreOn] = createSignal(false);
  const made = createRoot(() => {
    const posted = createNotices({ log: () => {}, showLog: () => {} });
    const shown = createSessionView({
      notices: posted,
      failureActions: () => [],
      recoveryActions: () => [],
      restoreActions: () => [turnOn],
      restoreOn,
    });
    return { notices: posted, view: shown };
  });
  const { notices, view } = made;
  view.coldNotice({ text: 'Started cold.', turnOn: true });
  expect(notices.list()).toMatchObject([{ actions: [turnOn] }]);
  setRestoreOn(true);
  await Promise.resolve();
  expect(notices.list()).toEqual([]);
});
