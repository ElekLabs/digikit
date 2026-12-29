import { createRoot } from 'solid-js';
import { expect, test } from 'vitest';
import { createCommandRouter } from '../src/commands/command-router';
import { CONFIRMATION_MS, createStatusMessage, type StatusClock } from '../src/shell/status-message';

function rig() {
  let now = 0;
  let pending: { at: number; run(): void } | undefined;
  const clock: StatusClock = {
    after(ms, run) {
      const entry = { at: now + ms, run };
      pending = entry;
      return () => {
        if (pending === entry) pending = undefined;
      };
    },
  };
  const advance = (ms: number) => {
    now += ms;
    if (pending && pending.at <= now) {
      const { run } = pending;
      pending = undefined;
      run();
    }
  };
  return { status: createRoot(() => createStatusMessage(clock)), advance };
}

test('a confirmation clears itself after its time; progress stays until replaced', () => {
  const { status, advance } = rig();
  status.progress('Reloading modules…');
  advance(10 * CONFIRMATION_MS);
  expect(status.text()).toBe('Reloading modules…');
  status.confirm('Workspace saved.');
  advance(CONFIRMATION_MS - 1);
  expect(status.text()).toBe('Workspace saved.');
  advance(1);
  expect(status.text()).toBe('');
});

test('a later message ends the clearing of an earlier confirmation', () => {
  const { status, advance } = rig();
  status.confirm('Workspace saved.');
  advance(CONFIRMATION_MS - 1);
  status.progress('Reloading modules…');
  advance(CONFIRMATION_MS);
  expect(status.text()).toBe('Reloading modules…');
});

test('a second confirmation lives its own full time', () => {
  const { status, advance } = rig();
  status.confirm('Checkpoint saved.');
  advance(CONFIRMATION_MS - 1);
  status.confirm('Workspace saved.');
  advance(CONFIRMATION_MS - 1);
  expect(status.text()).toBe('Workspace saved.');
  advance(1);
  expect(status.text()).toBe('');
});

test('a refused command shows its reason in the status bar and clears it after the time; it is no failure', () => {
  const { status, advance } = rig();
  const router = createCommandRouter({
    session: {
      submit: async () => ({ kind: 'done' }),
      explain: () => ({ visible: true, enabled: false, reason: 'Wait for Saving workspace to finish' }),
    },
    owners: {},
    say: status.confirm,
  });
  router.run('save');
  expect(status.text()).toBe('Wait for Saving workspace to finish');
  advance(CONFIRMATION_MS);
  expect(status.text()).toBe('');
});
