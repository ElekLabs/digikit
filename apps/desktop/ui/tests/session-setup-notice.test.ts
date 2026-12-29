import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import type { SetupResult } from '../src/emulator/run-state';
import { createNotices } from '../src/notices/notices';
import { createSetupNotice } from '../src/session/setup-notice';

function make() {
  const [setup, setSetup] = createSignal<SetupResult | undefined>('done');
  const [report, setReport] = createSignal<string>();
  const [emulator, setEmulator] = createSignal(true);
  const notices = createRoot(() => {
    const made = createNotices({ log: vi.fn(), showLog: () => {} });
    createSetupNotice({ notices: made, emulator, setup, runtimeReport: report });
    return made;
  });
  return { notices, setSetup, setReport, setEmulator };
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
        key: 'core-only',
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
    expect(notices.list()).toMatchObject([{ key: 'core-only', text: 'Core only: package incompatible' }]);
    setReport(undefined);
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
  });
});

describe('setup notice on a hardware device', () => {
  it('shows the runtime report as the same one notice, and the emulator setup of an earlier run does not count', async () => {
    const { notices, setSetup, setReport, setEmulator } = make();
    setSetup({ kind: 'failed', what: 'the default modules', reason: 'busy.' });
    setEmulator(false);
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
    setReport('Core only: package missing');
    await Promise.resolve();
    expect(notices.list()).toMatchObject([{ key: 'core-only', tone: 'warn', text: 'Core only: package missing' }]);
    setReport(undefined);
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
  });
});
