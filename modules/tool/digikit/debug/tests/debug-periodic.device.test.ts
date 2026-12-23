import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { expect } from 'vitest';
import type { PatchedSession } from '@digi/test-support/device/test-runtime';
import { waitFrames } from '@digi/regression/runtime/debug-kit.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { ofKind } from '@digi/regression/runtime/runtime-menu.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware: 'the DSP diagnostics words and the running-DSP check are written by the DSP; a link responder writes none',
  devices: ['dt2'],
  dsp: 'sharc',
  modules: ['core/services/machines'],
});

/** A coupled boot (dsp 'sharc': the diagnostics words are written by the running DSP; a link responder writes none) with the debug module for 32 s: a HEALTH snapshot every ten seconds (15,000 blocks), the stable period (30 s) logged once, DSP diagnostics
 * logged quietly (a full set of eight events at the first poll, then every ten seconds), and a running DSP is never reported stopped. */
async function expectPeriodicEvents(runtime: PatchedSession): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  await installWithDebug(runtime);
  await waitFrames(runtime, 48_000);
  const log = await dk.readLog();
  const health = ofKind(log, LOG_KIND.HEALTH);
  const gap = (a: { time: number }, b: { time: number }) => b.time - a.time;
  expect(health.length, 'a HEALTH snapshot every ten seconds').toBeGreaterThanOrEqual(3);
  const expectTenSeconds = (n: number) => {
    expect(n).toBeGreaterThanOrEqual(14_000);
    expect(n).toBeLessThan(16_500);
  };
  for (let i = 1; i < health.length; i++) expectTenSeconds(gap(health[i - 1]!, health[i]!));
  expect(ofKind(log, LOG_KIND.STABLE), 'the stable period is logged once').toHaveLength(1);

  const diag = ofKind(log, LOG_KIND.DSP_DIAG);
  const starts = diag.filter((e) => (e.args[0]! & 0xff) === 0);
  expect(
    starts.map((e) => e.args[0]! >>> 8),
    'every set holds all 32 words of the DSP diagnostics (watch::DIAG_WORDS)',
  ).toEqual(starts.map(() => 32));
  expect(diag.length, 'a full set (32 words, eight events) at the first poll and at each later one').toBe(
    8 * starts.length,
  );
  expect(starts.length).toBeGreaterThanOrEqual(3);
  expect(starts.length).toBeLessThanOrEqual(5);
  for (let i = 2; i < starts.length; i++) expectTenSeconds(gap(starts[i - 1]!, starts[i]!));
  expect(ofKind(log, LOG_KIND.DSP_STOPPED), 'a running DSP is never reported stopped').toEqual([]);
  await session.expectNoFault('periodic events');
}

runtimeTests(
  'the periodic events: HEALTH every ten seconds, STABLE once, quiet DSP diagnostics',
  expectPeriodicEvents,
  { dsp: 'sharc',
    devices: ['dt2'],
    full: true,
  },
);
