import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import { expect, test, vi } from 'vitest';
import { createActivity, type Work } from '../../src/dsp-page/recording/activity';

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
