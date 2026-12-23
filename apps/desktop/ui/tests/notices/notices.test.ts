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

const texts = (notices: ReturnType<typeof make>['notices']) => notices.rows().map((n) => n.text);

test('the banner is one row: the most severe notice, and of equal severity the newest', () => {
  const { notices } = make();
  notices.post({ tone: 'info', text: 'Why it started cold' });
  notices.post({ tone: 'error', text: 'Start failed.' });
  notices.post({ tone: 'warn', text: 'Core only' });
  notices.post({ tone: 'error', text: 'Save failed.' });
  expect(texts(notices)).toEqual(['Save failed.']);
  expect(notices.hidden()).toBe(3);
});

test('a notice that replaces one of its key is the newest of its severity', () => {
  const { notices } = make();
  notices.post({ key: 'a', tone: 'error', text: 'A1' });
  notices.post({ key: 'b', tone: 'error', text: 'B' });
  notices.post({ key: 'a', tone: 'error', text: 'A2' });
  expect(notices.list().map((n) => n.text)).toEqual(['A2', 'B']);
  expect(texts(notices)).toEqual(['A2']);
});

test('dismissing the shown notice reveals the next; expanding lists all in order and the list closes when one is left', () => {
  const { notices } = make();
  notices.post({ tone: 'info', text: 'Info' });
  notices.post({ tone: 'warn', text: 'Warn' });
  notices.post({ tone: 'error', text: 'Error' });
  notices.expand();
  expect(texts(notices)).toEqual(['Error', 'Warn', 'Info']);
  expect(notices.hidden()).toBe(0);
  notices.dismiss(notices.rows()[0]!.id);
  expect(texts(notices)).toEqual(['Warn', 'Info']);
  notices.dismiss(notices.rows()[0]!.id);
  expect(notices.expanded()).toBe(false);
  notices.post({ tone: 'error', text: 'Again' });
  expect(texts(notices)).toEqual(['Again']);
  expect(notices.hidden()).toBe(1);
  notices.collapse();
  expect(notices.expanded()).toBe(false);
});
