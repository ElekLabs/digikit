import { expect, test } from 'vitest';
import { withPausedFxProtocol } from '../runtime/fx-session.ts';
import { type PatchedSession } from '@digi/test-support/device/test-runtime';
import { fakeSession } from '@digi/test-support/fakes/fake-session';

const runtimeOf = (call: () => Promise<unknown>) =>
  ({ session: fakeSession({ status: async () => ({ mode: 'paused' }), client: { call } }) }) as Pick<
    PatchedSession,
    'session'
  >;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

test('a long operation ends when it ends: no wall time bounds it', async () => {
  const result = await withPausedFxProtocol(
    runtimeOf(async () => ({})),
    async () => {
      await sleep(150);
      return 'done';
    },
  );
  expect(result).toBe('done');
});
