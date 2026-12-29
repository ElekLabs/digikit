import fs from 'node:fs';
import { be32 } from '@digi/dk-session';
import { samplerClient } from '@digi/dk-session/sampler';
import { RpcError } from '@digi/control-client';
import { stepWithProgress } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeSuite } from '@digi/regression/runtime/runtime-tests.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';

/**
 * The sampler of the debug module on the firmware: the CPU enters its handler through the vector word of PIT1 and the samples arrive; after a stop,
 * an unload, a reload and a CPU reset the timer is off and the word is the firmware's again (what is a host test: the order of the register writes,
 * the lease, the window and its pages, `sampler.test.ts`; the handler's instructions, `sampler_handler.rs`).
 */
const VECTOR_WORD = 0x40000338;
const STOCK = 0x40001252;
/** PCSR of PIT1 in the upper half of the longword; EN is bit 0, PIE bit 3. */
const PIT1 = 0xfc084000;

runtimeSuite('debug sampler', {
    dsp: 'zero',
    setup: async (rt) => {
      await expectRuntimeReady(rt.session);
      await installWithDebug(rt);
    },
  }, (runtime) => {
  test('samples arrive while on; a stop, an unload, a reload and a reset leave the timer off and the vector as before', async () => {
    const rt = await runtime();
    const { dk, session } = rt;
    const { device } = session.options;
    const sampler = samplerClient(dk);
    const { cf } = memory(session);
    const path = moduleStorePath(device, 'digikit/debug');
    const timer = async () => (await cf(PIT1)) >>> 16;
    const expectOff = async (when: string) => {
      expect(await cf(VECTOR_WORD), `the vector ${when}`).toBe(STOCK);
      expect((await timer()) & 9, `PIT1 ${when}`).toBe(0);
    };
    const start = async () => {
      expect((await sampler.start(1000)).status).toBe('running');
      expect(await cf(VECTOR_WORD), 'our handler is in the vector word').not.toBe(STOCK);
      expect((await timer()) & 9, 'PIT1 runs with its interrupt').toBe(9);
    };
    await expectOff('before the first start');

    await start();
    let after = 0;
    const window = await expectPollEmulated(
      session,
      async () => {
        const got = await sampler.read(after);
        after = got.window;
        return got;
      },
      (got) => expect(got.taken, 'samples arrive').toBeGreaterThan(500),
      { emulatedMs: 20_000, intervalMs: 1000 },
    );
    expect(window.rows.length, 'with addresses').toBeGreaterThan(0);
    console.log(
      `sampler window: taken ${window.taken}, idle ${window.idle}, handler ${window.handler}, outside ${window.outside}, dropped ${window.dropped}, rows ${window.rows.length}`,
    );
    expect((await sampler.stop()).status).toBe('off');
    await expectOff('after a stop');

    await start();
    expect(await dk.unloadAndWait(path), 'unload while on').toEqual({ result: 0, unloaded: true });
    await expectOff('after the unload');
    expect(await dk.loadAndWait(path)).toEqual({ result: 0, unloaded: false });

    await start();
    // result 0 of a reload: the old module was taken down and the new one is loaded
    expect(await dk.reloadAndWait(path), 'reload while on').toEqual({ result: 0, unloaded: true });
    await expectOff('after the reload');

    // the fault injector, loaded live so that the boot after the crash does not load it again: mode 0 runs an illegal instruction in its tick
    // 3000 blocks after its first one; the CPU takes the firmware's vector, as on the device, and the firmware resets
    await rpc(session, 'cpu.exceptions', { deliver: true });
    await dk.put('cfg/crash-after.bin', Buffer.concat([be32(3000), Buffer.from([0])]));
    const crash = moduleStorePath(device, 'test/dyn-crash');
    await dk.put(crash, fs.readFileSync(moduleArtifact(device, 'test/dyn-crash')));
    expect(await dk.loadAndWait(crash)).toEqual({ result: 0, unloaded: false });
    await start();
    session.client.drainEvents();
    let reset = false;
    for (let step = 0; step < 4000; step++) {
      // the daemon refuses steps during the cold boot
      await stepWithProgress(session.client, 400_000).catch((error) => {
        if (!(error instanceof RpcError)) throw error;
      });
      const events = session.client.drainEvents();
      reset ||= events.some((event) => event.kind === 'cpu.reset');
      if (reset && events.some((event) => event.kind === 'firmware.loaded')) break;
    }
    expect(reset, 'the CPU faulted and was reset').toBe(true);
    await expectRuntimeReady(session);
    await expectOff('after a reset');
    expect((await sampler.state()).status).toBe('off');
  });
});
