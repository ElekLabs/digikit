import { createRoot } from 'solid-js';
import { expect, test, vi } from 'vitest';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import { createNotices } from '../../src/notices/notices';

const make = () => {
  const log = vi.fn();
  return { log, notices: createRoot(() => createNotices({ log, showLog: () => {} })) };
};

// the owner decides what is written to the Log and what is shown: one line per notice, none for a failure that was already written
test.each([
  {
    name: 'an error notice writes one line, and its message is the detail only when it differs',
    run: async ({ notices }: ReturnType<typeof make>) => {
      notices.post({ tone: 'error', text: 'Sync failed' }, new Error('disk full'));
    },
    lines: [['error', 'Sync failed', 'disk full']],
    shown: ['Sync failed'],
  },
  {
    name: 'a notice for a failure a job already logged writes no line',
    run: async ({ notices }: ReturnType<typeof make>) => {
      const jobs = createRoot(() => createJobs(() => {}));
      const failure = await jobs
        .runJob('Write', { group: 'library' }, async () => Promise.reject(new Error('x')))
        .catch((e) => e);
      notices.post({ tone: 'error', text: 'Workspace not saved.' }, failure);
    },
    lines: [],
    shown: ['Workspace not saved.'],
  },
  {
    name: 'the same message while it is shown is one notice, and a failure it reports is not written twice',
    run: async ({ notices }: ReturnType<typeof make>) => {
      const failure = new Error('x');
      notices.post({ tone: 'error', text: 'Start failed.' }, failure);
      notices.post({ tone: 'error', text: 'Start failed.' }, failure);
    },
    lines: [['error', 'Start failed.', 'x']],
    shown: ['Start failed.'],
  },
  {
    name: 'dismiss removes the notice',
    run: async ({ notices }: ReturnType<typeof make>) => {
      notices.post({ tone: 'warn', text: 'Safe mode' });
      notices.dismiss(notices.list()[0]!.id);
    },
    lines: [['warn', 'Safe mode', undefined]],
    shown: [],
  },
])('$name', async ({ run, lines, shown }) => {
  const rig = make();
  await run(rig);
  expect(rig.log.mock.calls).toEqual(lines);
  expect(rig.notices.list().map((n) => n.text)).toEqual(shown);
});
