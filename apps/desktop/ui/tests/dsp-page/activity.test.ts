import { createCloseGuard } from '@digi/workbench-core/jobs/close-guard.ts';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import { expect, test, vi } from 'vitest';
import { memoryJournal } from '@digi/workbench-core/audition/test-project.ts';
import { createSpeaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import { createActivity, type Work } from '../../src/dsp-page/recording/activity';
import { createRecording } from '../../src/dsp-page/recording/recording';
import type { RecordingTarget } from '../../src/dsp-page/recording/recording-target';

const options = (quiet = vi.fn()) => ({
  module: 'acme/a',
  label: 'DSP test',
  phase: 'preparing' as const,
  quiet: () => quiet,
});

/** Work that goes on until `end` is called. */
function held() {
  let work!: Work;
  let end!: (error?: Error) => void;
  const run = (given: Work) => {
    work = given;
    return new Promise<void>((resolve, reject) => (end = (error) => (error ? reject(error) : resolve())));
  };
  return { run, work: () => work, end: (error?: Error) => end(error) };
}

/** A device whose take never ends by itself. */
const usbTarget = (): RecordingTarget => ({
  binding: {
    target: { kind: 'midi', port: 'P' },
    check: () => {},
    beforeLeave: () => () => true,
    session: () => new Promise(() => {}),
  },
  source: { kind: 'usb', selected: () => ({ inputs: [], choice: 'auto', input: { id: 'usb', name: 'USB' } }) },
  capture: { start: async () => 1, finish: async () => new ArrayBuffer(8) },
  saveWav: async () => null,
  quiet: () => () => {},
});

test('a wait for the user ends by stopping it, and the target is free after it', async () => {
  const jobs = createJobs();
  const quiet = vi.fn();
  const activity = createActivity(jobs);
  const going = held();
  const done = activity.run(options(quiet), going.run);
  going.work().say('running');
  activity.cancel();
  expect(activity.state().name).toBe('cancelling');
  // a cancelled run restores, and the restore is not ended by that cancel
  going.work().say('restoring');
  expect(going.work().stopped.aborted).toBe(false);
  going.work().ask('Load project 3 on the device.');
  expect(activity.state()).toMatchObject({ name: 'waiting', notice: 'Load project 3 on the device.' });
  activity.stopWaiting();
  expect(going.work().stopped.aborted).toBe(true);
  going.end(new Error('Not loaded.'));
  await expect(done).rejects.toThrow('Not loaded.');
  expect(activity.state().name).toBe('failed');
  expect(quiet).toHaveBeenCalledWith(true);
  expect(jobs.busy('target')).toBe(false);
  activity.dismiss();
  expect(activity.state().name).toBe('idle');
});

test('a cancel of the job ends the work; a second piece of work waits for the target', async () => {
  const jobs = createJobs();
  const activity = createActivity(jobs);
  const going = held();
  const done = activity.run(options(), going.run);
  const other = createActivity(jobs);
  await expect(other.run(options(), held().run)).rejects.toThrow('DSP test');
  expect(other.state().name).toBe('idle');
  jobs.currentJob()!.cancel!();
  expect(going.work().signal.aborted).toBe(true);
  going.end();
  await done;
  expect(activity.state().name).toBe('idle');
});

/** How each state is reached from the start of the work. */
const reach: Record<string, (activity: ReturnType<typeof createActivity>, work: Work) => void> = {
  preparing: () => {},
  recording: (_, work) => work.say('recording'),
  running: (_, work) => work.say('running'),
  restoring: (_, work) => work.say('restoring'),
  waiting: (_, work) => {
    work.say('restoring');
    work.ask('Load project 1.');
  },
  cancelling: (activity, work) => {
    work.say('running');
    activity.cancel();
  },
  reloading: () => {},
  asking: (_, work) => work.ask('Load project 1.'),
};
/** Every way to end work. Closing the dialog or leaving the page is none of them (recording.test.tsx). */
const ways = {
  Cancel: async (activity: ReturnType<typeof createActivity>) => activity.cancel(),
  'the status bar': async (_: unknown, jobs: ReturnType<typeof createJobs>) => jobs.currentJob()?.cancel?.(),
  'closing the app': async (_: unknown, jobs: ReturnType<typeof createJobs>) => {
    const guard = createCloseGuard(jobs, async () => {});
    await guard.stopWork(guard.warning()!.message);
  },
  'Stop waiting': async (activity: ReturnType<typeof createActivity>) => activity.stopWaiting(),
};
type Way = keyof typeof ways;
const cancels: Way[] = ['Cancel', 'the status bar', 'closing the app'];

// The project is loaded again unless the restore is ended, and only these end it; the journal then names it.
test.each<[string, { cancels: Way[]; stops: Way[] }]>([
  ['preparing', { cancels, stops: [] }],
  ['recording', { cancels, stops: [] }],
  ['running', { cancels, stops: [] }],
  ['restoring', { cancels: [], stops: [] }],
  ['waiting', { cancels: [], stops: ['Stop waiting'] }],
  ['cancelling', { cancels: [], stops: [] }],
  ['reloading', { cancels, stops: [] }],
  ['asking', { cancels, stops: ['Stop waiting'] }],
])('%s: what each way to end it does', async (name, expected) => {
  for (const way of Object.keys(ways) as Way[]) {
    const jobs = createJobs();
    const activity = createActivity(jobs);
    const going = held();
    const phase = name === 'reloading' || name === 'asking' ? ('reloading' as const) : ('preparing' as const);
    void activity.run({ ...options(), phase, closeWarning: 'Runs.' }, going.run);
    reach[name]!(activity, going.work());
    expect(activity.state().name).toBe(name);
    const before = going.work().signal.aborted;
    await ways[way](activity, jobs);
    expect([way, going.work().signal.aborted && !before]).toEqual([way, expected.cancels.includes(way)]);
    expect([way, going.work().stopped.aborted]).toEqual([way, expected.stops.includes(way)]);
    going.end();
  }
});

test('a cancelled take that nobody saw does not hold the next opening', async () => {
  const jobs = createJobs();
  const recording = createRecording(jobs, createSpeaker(), memoryJournal());
  const target = (): RecordingTarget => usbTarget();
  const first = target();
  recording.show(first, 'acme/a');
  const takes = recording.session()!.takes;
  takes.chooseInput('usb');
  takes.setPrepared(true);
  void takes.record('dry');
  jobs.currentJob()!.cancel!();
  await vi.waitFor(() => expect(recording.busy()).toBe(false));
  recording.open();
  recording.show(first, 'acme/b');
  expect(recording.session()!.module).toBe('acme/b');
});
