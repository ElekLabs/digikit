import { memoryJournal, type TestProjectRecord } from '@digi/workbench-core/audition/test-project.ts';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import { expect, test, vi } from 'vitest';
import { createActivity } from '../../src/dsp-page/recording/activity';
import { createLeftProject, type ProjectTarget } from '../../src/dsp-page/recording/left-project';

const record: TestProjectRecord = {
  device: 'dev',
  identity: '',
  unit: '',
  module: 'acme/a',
  originalSlot: 0,
  testSlot: -1,
  slots: [{ slot: 0, name: 'KIT A' }],
  at: '',
  stage: 'created',
};
const target = {} as ProjectTarget;

test('the notice goes by itself once the user has loaded a project, and stays where the target does not say', async () => {
  const journal = memoryJournal();
  await journal.write(record);
  const loaded = vi.fn(async () => false);
  const left = createLeftProject(createActivity(createJobs()), journal, loaded);
  left.watch(target);
  await vi.waitFor(() => expect(left.record()).toEqual(record));
  loaded.mockRejectedValueOnce(new Error('Offline'));
  await left.check();
  expect(left.record()).toEqual(record);
  loaded.mockResolvedValueOnce(true);
  await left.check();
  expect(left.record()).toBeUndefined();
  expect(await journal.read()).toBeUndefined();
});
