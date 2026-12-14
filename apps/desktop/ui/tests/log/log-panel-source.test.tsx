// @vitest-environment happy-dom

import { expect, test } from 'vitest';
import { render } from 'solid-js/web';
import { createSignal } from 'solid-js';
import LogPanel from '../../src/log/LogPanel';

// The Source menu when the emulator's module names arrive after the panel is up: the options that were there stay the same elements
// and the choice survives (a native list loses its choice when its options are replaced under it).
test('a module list that arrives later adds options and keeps the existing ones and the selection', () => {
  const [modules, setModules] = createSignal<string[]>([]);
  const root = document.createElement('div');
  document.body.append(root);
  const log = {
    entries: () => [],
    unread: () => 0,
    markSeen() {},
    followOn: () => true,
    setFollowOn() {},
    show: () => 'debug',
    setShow() {},
    clear() {},
  };
  const follow = {
    status: () => ({ emulator: 'following', device: 'absent' }),
    modules: () => ({ emulator: modules(), device: [] }),
    config: () => ({ emulator: undefined, device: undefined }),
    logcfg: () => ({ emulator: undefined, device: undefined }),
    cardlog: () => ({ emulator: undefined, device: undefined }),
  };
  render(
    () => (
      <LogPanel
        host={{} as never}
        follow={follow as never}
        log={log as never}
        close={() => {}}
        emulatorRunning={() => true}
        devicePort={() => undefined}
        toggleKey="Ctrl+J"
      />
    ),
    root,
  );
  const select = root.querySelector('select[aria-label="Source"]') as HTMLSelectElement;
  const before = [...select.options];
  expect(before.length).toBeGreaterThan(1);
  select.value = 'transfer';
  select.dispatchEvent(new Event('change', { bubbles: true }));
  expect(select.value).toBe('transfer');
  setModules(['alpha', 'beta']);
  const after = [...select.options];
  expect(after.length).toBeGreaterThan(before.length);
  before.forEach((o) => expect(after).toContain(o));
  expect(select.value).toBe('transfer');
});
