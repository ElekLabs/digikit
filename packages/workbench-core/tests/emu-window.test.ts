import { describe, expect, it } from 'vitest';
import { emuWindowStats } from '../src/profile/emu-window.ts';
import type { StatsSource } from '../src/calibration/stats.ts';

const base = { clear: async () => ({}), stop: async () => undefined } as unknown as StatsSource;

describe('emuWindowStats', () => {
  it('clears the tier counters when the window opens and reads them, without a reset, when it closes', async () => {
    const calls: [string, unknown][] = [];
    const call = async (method: string, params?: Record<string, unknown>) => {
      calls.push([method, params]);
      return (method === 'sharc.tier_report' ? { fast: true, cov: true, roots: [] } : { restarts: 0 }) as never;
    };
    const { stats, window } = emuWindowStats(base, call);
    await stats.clear();
    await stats.stop();
    const tier = calls.filter(([m]) => m === 'sharc.tier_report');
    expect(tier).toEqual([
      ['sharc.tier_report', { cov: true, reset: true }],
      ['sharc.tier_report', undefined],
    ]);
    expect(window()?.tier).toEqual({ fast: true, cov: true, roots: [] });
  });
});
