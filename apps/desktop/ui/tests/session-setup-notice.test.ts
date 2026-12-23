import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import type { SetupResult } from '../src/emulator/run-state';
import { createNotices } from '../src/notices/notices';
import { createSetupNotice } from '../src/session/setup-notice';

function make() {
  const [setup, setSetup] = createSignal<SetupResult | undefined>('done');
  const [report, setReport] = createSignal<string>();
  const notices = createRoot(() => {
    const made = createNotices({ log: vi.fn(), showLog: () => {} });
    createSetupNotice({ notices: made, setup, runtimeReport: report });
    return made;
  });
  return { notices, setSetup, setReport };
}

describe('setup notice', () => {
  it('shows one notice with the reason and the build command for a failed package, even when the runtime reports core-only too', async () => {
    const { notices, setSetup, setReport } = make();
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
    setSetup({
      kind: 'failed',
      what: 'the system package',
      reason: 'its parts are not built.',
      fix: 'Build it with nx run core/runtime:package.',
    });
    setReport('Core only: package missing');
    await Promise.resolve();
    expect(notices.list()).toMatchObject([
      {
        key: 'emulator-setup',
        tone: 'warn',
        text: 'The emulator started without the system package: its parts are not built. Build it with nx run core/runtime:package. It runs core only.',
      },
    ]);
    setSetup(undefined);
    setReport(undefined);
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
  });

  it('shows the runtime text as the one notice when it reports core-only and no setup failed, and a clean boot clears it', async () => {
    const { notices, setReport } = make();
    setReport('Core only: package incompatible');
    await Promise.resolve();
    expect(notices.list()).toMatchObject([{ key: 'emulator-setup', text: 'Core only: package incompatible' }]);
    setReport(undefined);
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
  });
});
