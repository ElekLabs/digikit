import assert from 'node:assert/strict';
import { test } from 'vitest';
import { RpcError } from '@digi/control-client';
import { createSupervisor } from '@digi/control-client';
import { retryBusy } from '../src/dev/busy.ts';

const busy = () => new RpcError(3, 'a job is running');

test('BUSY waits for the running job and retries; nothing cancels the job', async () => {
  const calls: string[] = [];
  let left = 3;
  let waited = 0;
  const got = await retryBusy(
    async () => {
      calls.push('dev.reload');
      if (left-- > 0) throw busy();
      return 'ok';
    },
    { onWait: () => waited++ },
  );
  assert.equal(got, 'ok');
  assert.deepEqual(calls, ['dev.reload', 'dev.reload', 'dev.reload', 'dev.reload']);
  assert.equal(waited, 1, 'the wait is announced once');
});

test('the BUSY backstop fails naming the daemon and leaves the job running', async () => {
  const calls: string[] = [];
  await assert.rejects(
    retryBusy(
      async () => {
        calls.push('call');
        throw busy();
      },
      { daemon: '/runs/x', supervisor: createSupervisor({ backstopMs: { held: 250 } }) },
    ),
    /daemon in \/runs\/x is still busy.*job was left intact/,
  );
  assert.ok(calls.length > 1, 'the call is retried until the backstop');
  assert.ok(!calls.includes('cancel'));
});

test('other errors pass through at once', async () => {
  await assert.rejects(
    retryBusy(async () => {
      throw new RpcError(4, 'no patch record');
    }),
    /no patch record/,
  );
});
