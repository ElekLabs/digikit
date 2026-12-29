// "May the app close now?" (jobs/close-guard.ts): the question per flash phase with and without unsaved changes, and the stop before a quit.
import { expect, test } from 'vitest';
import { flashCloseWarning, type FlashRun } from '../src/firmware/close-warning.ts';
import { IDLE, type FlashState } from '../src/firmware/firmware-core.ts';
import { closeQuestion, createCloseGuard, pendingWarning } from '../src/jobs/close-guard.ts';
import { createJobs } from '../src/jobs/jobs.ts';

const sending = (over: Partial<Extract<FlashState, { phase: 'sending' }>> = {}): FlashState => ({
  phase: 'sending',
  sent: 10,
  total: 100,
  startedMs: 0,
  nowMs: 0,
  unit: 'bytes',
  ...over,
});
const rebooting = (stage: 'leaving' | 'asking', setup?: { text: string }): FlashState => ({
  phase: 'rebooting',
  stage,
  sinceMs: 0,
  nowMs: 0,
  ...(setup && { setup }),
});
const stopped: FlashState = { phase: 'stopped', reason: 'cancelled', sent: 0, total: 1, message: '' };
const failed: FlashState = { phase: 'failed', code: 'send', message: '' };
const done: FlashState = { phase: 'done', message: '', lines: [] };
const device: FlashRun = { emulator: false, setup: true };
const emulator: FlashRun = { emulator: true, setup: true };

const keep = /keeps its present firmware/;
test.each([
  ['preparing', IDLE, device, 'Keep Sending', keep, true],
  ['sending', sending(), device, 'Keep Sending', keep, true],
  ['the device checking', sending({ sent: 100, checking: true }), device, 'Keep Sending', keep, true],
  ['sending to the emulator', sending(), emulator, 'Keep Sending', /The emulator keeps/, true],
  ['the menu route, not all sent', sending({ unit: undefined }), device, 'Keep Sending', keep, true],
  ['committed', sending({ flashing: true }), device, 'Keep Waiting', /writes it and restarts by itself/, false],
  ['the menu route, all sent', sending({ unit: undefined, sent: 100 }), device, 'Keep Waiting', /by itself/, false],
  ['the device writing', rebooting('leaving'), device, 'Keep Waiting', /modules are then not installed/, false],
  ['a restore writing', rebooting('leaving'), { ...device, setup: false }, 'Keep Waiting', /not checked/, false],
  ['the emulator writing', rebooting('leaving'), emulator, 'Keep Waiting', /does not finish/, false],
  ['installing', rebooting('asking', { text: 'x' }), device, 'Keep Installing', /being installed\. Quit/, false],
  ['installing after the verdict', done, device, 'Keep Installing', /being installed/, false],
  ['installing in the emulator', done, emulator, 'Keep Installing', /in the emulator/, false],
] as const)('a flash that is %s warns', (_name, state, flash, stay, message, stop) => {
  const warned = flashCloseWarning(state, flash)!;
  expect(warned).toMatchObject({ stay });
  expect(warned.message).toMatch(message);
  expect(warned.stop ?? false).toBe(stop);
});

test.each([
  ['a restore that is done', done, { ...device, setup: false }],
  ['stopped', stopped, device],
  ['failed', failed, device],
])('a flash that is %s does not warn', (_name, state, flash) => {
  expect(flashCloseWarning(state, flash)).toBeUndefined();
});

const warning = { message: 'Running.', stay: 'Keep' };
const unsaved = { message: 'Save W?', save: 'Save', discard: "Don't Save" };
test.each([
  ['no job, nothing unsaved', undefined, undefined, undefined],
  ['no job, unsaved changes', undefined, unsaved, { kind: 'save', ...unsaved }],
  ['a job', warning, undefined, { kind: 'confirm', message: 'Running.', quit: 'Quit', stay: 'Keep' }],
  [
    'a job and unsaved changes',
    warning,
    unsaved,
    { kind: 'save', message: 'Running. Save W?', save: 'Save and Quit', discard: 'Quit Without Saving', stay: 'Keep' },
  ],
])('%s', (_name, job, changes, question) => {
  expect(closeQuestion(job, changes)).toEqual(question);
});

/** A job that runs until it is cancelled or finished, with the warning. */
function run(jobs: ReturnType<typeof createJobs>, stop: boolean, obeys = true) {
  let finish!: () => void;
  const cancelled: string[] = [];
  const job = jobs.runJob(
    'Flashing',
    { group: 'target', cancel: () => (cancelled.push('cancel'), obeys && finish()) },
    (handle) => {
      handle.warnOnClose?.({ ...warning, ...(stop && { stop: true }) });
      return new Promise<void>((resolve) => (finish = resolve));
    },
  );
  return { job, cancelled, finish: () => finish() };
}

test('the running job answers, and no longer once it has ended', async () => {
  const jobs = createJobs();
  expect(pendingWarning(jobs.jobs())).toBeUndefined();
  const running = run(jobs, false);
  expect(createCloseGuard(jobs).warning()).toEqual(warning);
  running.finish();
  await running.job;
  expect(createCloseGuard(jobs).warning()).toBeUndefined();
});

test('stopWork cancels what is to be stopped and waits for its end; the rest runs on', async () => {
  const jobs = createJobs();
  const left = run(jobs, false);
  await createCloseGuard(jobs).stopWork(warning.message);
  expect(left.cancelled).toEqual([]);
  left.finish();
  await left.job;

  const sent = run(jobs, true);
  await createCloseGuard(jobs, () => new Promise(() => {})).stopWork(warning.message);
  expect(sent.cancelled).toEqual(['cancel']);
  expect(jobs.jobs().list).toEqual([]);
});

test('stopWork goes on after its limit when the job does not end', async () => {
  const jobs = createJobs();
  const stuck = run(jobs, true, false);
  await createCloseGuard(jobs, async () => {}).stopWork(warning.message);
  expect(stuck.cancelled).toEqual(['cancel']);
  expect(jobs.jobs().list).toHaveLength(1);
  stuck.finish();
});

test('stopWork stops nothing when the job warns of something else than was asked', async () => {
  const jobs = createJobs();
  const moved = run(jobs, true);
  expect(await createCloseGuard(jobs).stopWork('Being sent.')).toBe(false);
  expect(moved.cancelled).toEqual([]);
  moved.finish();
});
