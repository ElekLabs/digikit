// The library read of the Transfer page (library-reader.ts), over a scan the test answers by hand.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { createLibraryReader } from '../src/library/library-reader.ts';
import type { LibraryListing } from '../src/modules/build-view.ts';

const listing = (device: string): LibraryListing => ({ device, modules: [], deps: undefined });

function setup() {
  const scans: { device: string; end(): void; fail(): void }[] = [];
  const published: string[] = [];
  const reader = createLibraryReader({
    scan: (device) =>
      new Promise((resolve, reject) => {
        scans.push({ device, end: () => resolve(listing(device)), fail: () => reject(new Error('no folder')) });
      }),
    publish: (l) => published.push(l.device),
  });
  /** Answer scan `i` and let what follows it run. */
  const answer = async (i: number, how: 'end' | 'fail' = 'end') => {
    scans[i]![how]();
    await new Promise<void>((r) => queueMicrotask(r));
    await new Promise<void>((r) => queueMicrotask(r));
  };
  return { reader, scans, published, answer };
}

test('three callers for one device share one scan', async () => {
  const { reader, scans, published, answer } = setup();
  const all = [reader.read('a'), reader.read('a'), reader.read('a')];
  assert.equal(scans.length, 1);
  await answer(0);
  await Promise.all(all);
  assert.deepEqual(published, ['a']);
  assert.equal(reader.state()?.state, 'ready');
});

test('a device that turns out to be another gives one more scan, and the first result is not shown', async () => {
  const { reader, scans, published, answer } = setup();
  const first = reader.read('a');
  const second = reader.read('b');
  assert.deepEqual(
    scans.map((s) => s.device),
    ['a', 'b'],
  );
  await answer(0);
  await first;
  assert.deepEqual(published, []);
  assert.equal(reader.state()?.state, 'reading');
  await answer(1);
  await second;
  assert.deepEqual(published, ['b']);
});

test('invalidations during a read give exactly one more, and the listing stays during it', async () => {
  const { reader, scans, answer } = setup();
  const read = reader.read('a');
  void reader.invalidate();
  void reader.invalidate();
  assert.equal(scans.length, 1);
  await answer(0);
  assert.equal(scans.length, 2);
  assert.equal(reader.state()?.state, 'reading');
  assert.equal(reader.state()?.listing?.device, 'a');
  await answer(1);
  await read;
  assert.equal(scans.length, 2);
  assert.equal(reader.state()?.state, 'ready');
});

test('invalidate with no read running reads the wanted device again; with none wanted it does nothing', async () => {
  const { reader, scans, answer } = setup();
  await reader.invalidate();
  assert.equal(scans.length, 0);
  const read = reader.read('a');
  await answer(0);
  await read;
  const again = reader.invalidate();
  assert.equal(scans.length, 2);
  await answer(1);
  await again;
});

test('a scan that fails leaves "reading", keeps the last listing and can be read again', async () => {
  const { reader, answer } = setup();
  const first = reader.read('a');
  await answer(0);
  await first;
  const second = reader.read('a');
  await answer(1, 'fail');
  await second;
  const state = reader.state();
  assert.equal(state?.state, 'failed');
  assert.equal(state?.state === 'failed' && state.error, 'no folder');
  assert.equal(state?.listing?.device, 'a');
  const third = reader.read('a');
  await answer(2);
  await third;
  assert.equal(reader.state()?.state, 'ready');
});
