import { expect } from 'vitest';
import { patchSetOf } from '@digi/test-support/rig/declared-patch-sets';
import { pollEmulated } from './runtime/waits.ts';
import type { PatchedSession } from '@digi/test-support/device/test-runtime';
import { timingContext, timePhase } from './timing.ts';

/** Boot identity and health only: runtime patch sets do not install remote-control modules. */
export async function expectRuntimeBoot({ session, dk }: PatchedSession): Promise<void> {
  await timePhase(
    'boot.validation',
    async () => {
      const identity = session.loadResult.runtime;
      const prepared = session.preparedRuntimeImage;
      if (prepared) {
        expect(session.loadResult.syx_sha256).toBe(prepared.syxSha256);
        expect(prepared.modules.length).toBeGreaterThan(0);
      } else {
        expect(identity?.patched).toBe(true);
        if (!identity?.patched) throw new Error('stock input did not produce a runtime patch identity');
        expect(identity.set).toBe(patchSetOf(session.options.runtime?.patchSet));
        expect(identity.base_sha256).toMatch(/^[a-f0-9]{64}$/);
        expect(identity.modules.length).toBeGreaterThan(0);
        expect(identity.cache_file).toBeTruthy();
      }
      expect(session.loadResult.start_used).toBeTruthy();
      await pollEmulated(session, async () => (await session.status()).cf.ready, Boolean, {
        emulatedMs: 20_000,
        message: 'the ColdFire runtime is ready',
      });
      const status = await session.status();
      expect(status.mode).toBe('free');
      expect(status.cf.ready).toBe(true);
      if (prepared) {
        expect(status.firmware?.syx_sha256).toBe(prepared.syxSha256);
        expect(status.firmware?.base_sha256).toBe(prepared.baseSha256);
      } else {
        // `resume` is the checkpoint report of this boot, not part of the patch identity.
        const runtime: Record<string, unknown> = { ...status.firmware?.runtime };
        delete runtime.resume;
        expect(runtime).toEqual(identity);
      }
      expect(dk.rpcChunk).toBe(16384);
      await session.expectNoFault('runtime boot');
    },
    timingContext(session),
  );
}
