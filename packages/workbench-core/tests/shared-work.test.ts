// Work shared by its key (packages/workbench-core/src/library/shared-work.ts).
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { createSharedWork } from '../src/library/shared-work.ts';

function gated() {
  const join = createSharedWork<number>();
  const runs: { stop: AbortSignal; finish(value: number): void }[] = [];
  const start = (stop: AbortSignal) => new Promise<number>((finish) => runs.push({ stop, finish }));
  return { join, runs, start };
}

test('a second asker joins the work that runs, and one leaving does not end it for the other', async () => {
  const { join, runs, start } = gated();
  const leaving = new AbortController();
  const first = join('k', start, leaving.signal);
  const second = join('k', start, new AbortController().signal);
  assert.equal(runs.length, 1);
  leaving.abort(new Error('left'));
  await assert.rejects(first, /left/);
  assert.equal(runs[0]!.stop.aborted, false);
  runs[0]!.finish(7);
  assert.equal(await second, 7);
});

test('the work is aborted when all have left, and a later asker starts it again', async () => {
  const { join, runs, start } = gated();
  const a = new AbortController();
  const b = new AbortController();
  const asked = [join('k', start, a.signal), join('k', start, b.signal)];
  a.abort();
  b.abort();
  await Promise.all(asked.map((p) => assert.rejects(p)));
  assert.equal(runs[0]!.stop.aborted, true);
  const again = join('k', start);
  assert.equal(runs.length, 2);
  runs[1]!.finish(1);
  assert.equal(await again, 1);
});
