// DkSession (dk-session dkupload-core.ts) asks the transport for the reply of a request even when the wall clock has passed the wait by the time it reads
// (a loaded host stalls the process): the transport, not the clock, says there is no reply.
import assert from 'node:assert/strict';
import { DkSession } from '@digi/dk-session';
import { FakeDevice } from '@digi/test-support/fakedevice';
import { afterEach, test, vi } from 'vitest';

afterEach(() => vi.restoreAllMocks());

test('a reply that is waiting is read although the clock jumped past the wait before the first read', async () => {
  let now = 0;
  vi.spyOn(Date, 'now').mockImplementation(() => (now += 1000)); // every read of the clock is a second later than the last, far past the 20 ms wait
  const s = new DkSession(new FakeDevice(), { timeoutMs: 20, retries: 0 });
  assert.equal(typeof (await s.info()).port, 'string'); // a reply, not a timeout
});
