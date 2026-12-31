// @vitest-environment happy-dom

import { expect, test, vi } from 'vitest';
import { Suspense, createComponent } from 'solid-js';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import { createSpeaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import { render } from 'solid-js/web';
import type { ProvisionPort } from '@digi/workbench-core/audition/provision.ts';
import type { TestProjectRecord } from '@digi/workbench-core/audition/test-project.ts';
import { createRecording } from '../../src/dsp-page/recording/recording';
import type { RecordingTarget } from '../../src/dsp-page/recording/recording-target';
import TargetTest from '../../src/dsp-page/recording/target-test/TargetTest';

const button = (root: Element, label: string) =>
  Array.from(root.querySelectorAll('button')).find((found) => found.textContent === label)!;

/** A target whose session fails, for a restore. */
const unreachable = () => ({
  binding: {
    target: { kind: 'midi' as const, port: 'MIDI port' },
    check: () => {},
    beforeLeave: () => () => true,
    session: async () => {
      throw new Error('Offline');
    },
  },
  quiet: () => () => {},
});

/** The target test on a device whose session fails, under a Suspense that shows if a read suspends. */
function renderOfflineTargetTest(readJournal: () => Promise<TestProjectRecord | undefined>, provision?: ProvisionPort) {
  const target: RecordingTarget = {
    binding: {
      target: { kind: 'midi', port: 'MIDI port' },
      check: () => {},
      beforeLeave: () => () => true,
      session: async () => {
        throw new Error('Offline');
      },
    },
    source: { kind: 'usb', selected: () => ({ inputs: [], choice: 'auto' }) },
    capture: { start: vi.fn(), finish: vi.fn() },
    saveWav: vi.fn(),
    quiet: () => () => {},
    provision,
  };
  const recording = createRecording(createJobs(), createSpeaker(), {
    read: readJournal,
    write: vi.fn(),
    clear: vi.fn(),
  });
  recording.show(target, 'acme/fx');
  const root = document.createElement('div');
  document.body.append(root);
  // createComponent, not JSX: its result is typed
  const dispose = render(
    () =>
      createComponent(Suspense, {
        fallback: 'suspended',
        get children() {
          return createComponent(TargetTest, { session: recording.session()! });
        },
      }),
    root,
  );
  return { root, dispose, recording };
}

test('the target test shows a failed device read as an error, not as still loading', async () => {
  const offline = async () => {
    throw new Error('Offline');
  };
  const { root, dispose } = renderOfflineTargetTest(async () => undefined, {
    rows: offline,
    install: offline,
    addToBootSelection: offline,
  });
  try {
    await vi.waitFor(() => expect(root.textContent).toContain('Modules did not read. Offline'));
    await vi.waitFor(() => expect(root.textContent).toContain('not readable'));
    expect(root.textContent).not.toContain('Checking modules');
    expect(button(root, 'Run target test').disabled).toBe(true);
  } finally {
    dispose();
    root.remove();
  }
});

test('a restore that fails says what to do with the project, and leaves the target free', async () => {
  const left = { testSlot: -1, device: 'other', originalSlot: 0, slots: [] } as unknown as TestProjectRecord;
  const { dispose, root, recording } = renderOfflineTargetTest(async () => left);
  try {
    recording.project.watch(unreachable());
    await vi.waitFor(() => expect(recording.project.canRestore()).toBe(true));
    await recording.project.restore();
    expect(recording.project.error()).toContain('Did not load your project (slot 1). Load it on the device. Offline');
    expect(recording.state().name).toBe('failed');
    // no test runs while the project is left
    expect(button(root, 'Run target test').disabled).toBe(true);
  } finally {
    dispose();
    root.remove();
  }
});
