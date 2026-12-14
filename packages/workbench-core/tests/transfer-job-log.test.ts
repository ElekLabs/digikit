// Every job writes to the app's Log (env.logJob): a start, its notes as they happen and its result. The pages keep no run lines.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import type { JobLogLine } from '../src/jobs/jobs.ts';
import { createFakeTransferApp } from '../src/transfer/fake-app.ts';
import { runLibrary } from '../src/transfer/run-library.ts';
import { runTransfer } from '../src/transfer/run-transfer.ts';
import type { TransferEnv } from '../src/transfer/env.ts';

const lines = (): { got: JobLogLine[]; env: Partial<TransferEnv> } => {
  const got: JobLogLine[] = [];
  return { got, env: { logJob: (l) => void got.push({ ...l, text: l.text.replace(/\d+\.\d s$/, '0.0 s') }) } };
};

test('a library job logs its start, the library notes as they happen and its result lines', async () => {
  const { got, env } = lines();
  let say!: (t: string | undefined) => void;
  const app = createFakeTransferApp({
    env: {
      ...env,
      library: {
        scan: async () => [],
        read: async () => new Uint8Array(),
        onNote: (l) => ((say = l), () => {}),
      },
    },
  });
  await runLibrary(app, 'Importing hello.dkmod', async () => {
    say('Compiling hello.dkmod for the device');
    return ['Added hello.dkmod'];
  });
  assert.deepEqual(
    got.map((l) => [l.group, l.level, l.text]),
    [
      ['library', 'info', 'Importing hello.dkmod…'],
      ['library', 'info', 'Compiling hello.dkmod for the device'],
      ['library', 'info', 'Added hello.dkmod'],
      ['library', 'info', 'Importing hello.dkmod: done in 0.0 s'],
    ],
  );
});

test('a failed library job logs an error line and keeps the page error', async () => {
  const { got, env } = lines();
  const app = createFakeTransferApp({ env });
  await runLibrary(app, 'Importing x.dkmod', async () => {
    throw new Error('no compiler');
  });
  assert.deepEqual(got.at(-1), {
    group: 'library',
    job: 1,
    level: 'error',
    text: 'Importing x.dkmod: failed: no compiler',
  });
  assert.equal(app.state.libraryError(), 'no compiler');
});

test('a target job logs its start, its result line and its end, and a failure at error level, which the banner shows and not a second page error', async () => {
  const { got, env } = lines();
  const app = createFakeTransferApp({ env });
  await runTransfer(app, 'Deleting', async () => {});
  assert.deepEqual(
    got.map((l) => [l.group, l.level, l.text.replace(/ on .*/, ' on …')]),
    [
      ['target', 'info', 'Deleting…'],
      ['target', 'info', 'deleted on …'],
      ['target', 'info', 'Deleting: done in 0.0 s'],
    ],
  );
  got.length = 0;
  await runTransfer(app, 'Deleting', async () => {
    throw new Error('refused');
  });
  assert.deepEqual(
    got.map((l) => [l.group, l.level, l.text]),
    [
      ['target', 'info', 'Deleting…'],
      ['target', 'error', 'Deleting: failed: refused'],
    ],
  );
  // the banner shows the job's error line (bannerEntries); the page keeps no error text of its own for a write
  assert.doesNotMatch(app.state.error(), /refused/);
});

test('a failed run keeps the lines of the run as detail, and a no reply reads as the page says it', async () => {
  const { got, env } = lines();
  const app = createFakeTransferApp({ env });
  await runTransfer(app, 'Installing', async () => {
    app.state.setLog(['Uploading a.dkm (10 bytes)']);
    throw Object.assign(new Error('no reply'), { kind: 'timeout' });
  });
  const failed = got.at(-1)!;
  assert.equal(failed.level, 'error');
  assert.match(failed.text, /^Installing: failed: No reply from /);
  assert.equal(failed.detail, 'Uploading a.dkm (10 bytes)');
});

test.each([
  ['done', async () => {}, undefined, 'info', 'Saving: done in 0.0 s'],
  [
    'failed',
    async () => Promise.reject(new Error('disk full\nat write')),
    undefined,
    'error',
    'Saving: failed: disk full',
  ],
  ['cancelled', async () => Promise.reject(new Error('stopped')), 'cancel', 'info', 'Saving: cancelled'],
] as const)('a job ends with one line: %s', async (_name, work, act, level, text) => {
  const { got, env } = lines();
  const app = createFakeTransferApp({ env });
  const run = app.jobs.runJob('Saving', { group: 'library', cancel: () => {} }, async () => {
    if (act) app.jobs.jobs().list[0]!.cancel?.();
    await work();
  });
  await run.catch(() => {});
  assert.deepEqual(
    got.map((l) => [l.level, l.text]),
    [
      ['info', 'Saving…'],
      [level, text],
    ],
  );
});

test('a job handle writes its progress detail once per change', async () => {
  const { got, env } = lines();
  const app = createFakeTransferApp({ env });
  await app.jobs.runJob('Flashing', { group: 'emulator' }, async (job) => {
    job.progress(0.1, 'Erasing');
    job.progress(0.2, 'Erasing');
    job.note('Writing');
  });
  assert.deepEqual(
    got.map((l) => l.text),
    ['Flashing…', 'Erasing', 'Writing', 'Flashing: done in 0.0 s'],
  );
});

test('a note the library repeats (it restores the one before a nested step) is logged once', async () => {
  const { got, env } = lines();
  let say!: (t: string | undefined) => void;
  const app = createFakeTransferApp({
    env: {
      ...env,
      library: { scan: async () => [], read: async () => new Uint8Array(), onNote: (l) => ((say = l), () => {}) },
    },
  });
  await runLibrary(app, 'Adding', async () => {
    say('Compiling x.dkmod for a device…');
    say('Building library…');
    say('Compiling x.dkmod for a device…'); // the nested step ended: the library says the earlier note again
    say(undefined);
  });
  assert.deepEqual(
    got.map((l) => l.text),
    ['Adding…', 'Compiling x.dkmod for a device…', 'Building library…', 'Adding: done in 0.0 s'],
  );
});

// what the run did stays in the Log when it is stopped, and a run of a session that was left says nothing
test('a stopped run logs its file lines as detail and one cancelled line', async () => {
  const { got, env } = lines();
  const app = createFakeTransferApp({ env });
  await runTransfer(app, 'Uploading', async () => {
    app.state.setLog(['Uploading a.dkm (10 bytes)', 'b.dkm already on the card']);
    throw Object.assign(new Error('stopped'), { kind: 'cancelled' });
  });
  assert.deepEqual(
    got.map((l) => [l.level, l.text, l.detail]),
    [
      ['info', 'Uploading…', undefined],
      ['info', 'uploading cancelled', 'Uploading a.dkm (10 bytes)\nb.dkm already on the card'],
      ['info', 'Uploading: cancelled', undefined],
    ],
  );
});

test('a run that returns its counts when stopped logs them with the file lines', async () => {
  const { got, env } = lines();
  const app = createFakeTransferApp({ env });
  await runTransfer(app, 'Uploading', async () => {
    app.state.setLog(['Uploading a.dkm (10 bytes)']);
    return { cancelled: '1 of 3 uploaded, 2 not sent' };
  });
  assert.deepEqual(
    got.slice(1, 2).map((l) => [l.text, l.detail]),
    [['uploading cancelled: 1 of 3 uploaded, 2 not sent', 'Uploading a.dkm (10 bytes)']],
  );
});

test.each([
  ['returns', async () => {}],
  [
    'throws',
    async () => {
      throw new Error('boom');
    },
  ],
])('a run whose session was left while it %s logs only its start', async (_name, work) => {
  const { got, env } = lines();
  const app = createFakeTransferApp({
    env: { ...env, extras: { samples: { lines: () => ['a.wav: verified'] } as never } },
  });
  app.state.setMode('samples');
  await runTransfer(app, 'Uploading', async () => {
    app.target.startOn({ kind: 'midi', port: 'other' });
    await work();
  });
  assert.deepEqual(
    got.map((l) => l.text),
    ['Uploading…'],
  );
});
