import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import type { SetupResult } from '../src/emulator/run-state';
import { createNotices } from '../src/notices/notices';
import { createSetupNotice } from '../src/session/setup-notice';

describe('setup notice', () => {
  it('warns once with the reason while the emulator runs without part of its setup, and goes with the next boot', async () => {
    const [setup, setSetup] = createSignal<SetupResult | undefined>('done');
    const notices = createRoot(() => {
      const made = createNotices({ log: vi.fn(), showLog: () => {} });
      createSetupNotice({ notices: made, setup });
      return made;
    });
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
    setSetup({ kind: 'failed', what: 'the system package', reason: 'its parts are not built' });
    await Promise.resolve();
    expect(notices.list()).toMatchObject([
      {
        key: 'emulator-setup',
        tone: 'warn',
        text: 'The emulator started without the system package: its parts are not built',
      },
    ]);
    setSetup(undefined);
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
  });
});
