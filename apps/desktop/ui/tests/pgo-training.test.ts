// The development action that trains the PGO profile: what it tells the user after the trainer (a fake Host) has run.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { createFakeHost } from '@digi/workbench-core/host/fake-host.ts';
import { TRAINED_NOTE, trainPgo } from '../src/pgo-training.ts';

test('a trained profile is reported with the note that the running app keeps its old build', async () => {
  const host = createFakeHost({
    'pgo.train': async (_target: string, onLine: (line: string) => void) => {
      onLine('phase key: 1 s');
      return 0;
    },
  });
  const lines: string[] = [];
  const done = await trainPgo(host.pgo!, 'both', (line) => lines.push(line));
  assert.equal(done.ok, true);
  assert.ok(done.message.endsWith(TRAINED_NOTE));
  assert.deepEqual(lines, ['phase key: 1 s']);
});

test('a failed training and a refused one are reported without the restart note', async () => {
  const failed = await trainPgo(createFakeHost({ 'pgo.train': () => 1 }).pgo!, 'dn2', () => {});
  assert.deepEqual(failed, { ok: false, message: 'Training the dn2 PGO profile failed (exit 1); see its output.' });
  const refused = await trainPgo(
    createFakeHost({
      'pgo.train': () => {
        throw new Error('A PGO training is already running.');
      },
    }).pgo!,
    'all',
    () => {},
  );
  assert.deepEqual(refused, { ok: false, message: 'A PGO training is already running.' });
});
