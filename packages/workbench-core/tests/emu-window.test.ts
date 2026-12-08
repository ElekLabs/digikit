import { describe, expect, it } from 'vitest';
import { emuWindowStats } from '../src/profile/emu-window.ts';
import type { StatsSource } from '../src/calibration/stats.ts';

const base = { clear: async () => ({}), stop: async () => undefined } as unknown as StatsSource;

describe('emuWindowStats', () => {
  it('clears the tier counters when the window opens, reads them when it closes and puts the cov switch back', async () => {
    const calls: [string, unknown][] = [];
    let cov = false;
    const call = async (method: string, params?: Record<string, unknown>) => {
      calls.push([method, params]);
      if (method === 'sharc.tier_report' && params && 'cov' in params) cov = Boolean(params.cov);
      return (method === 'sharc.tier_report' ? { fast: true, cov: cov, roots: [] } : { restarts: 0 }) as never;
    };
    const { stats, window } = emuWindowStats(base, call);
    await stats.clear();
    await stats.stop();
    const tier = calls.filter(([m]) => m === 'sharc.tier_report');
    expect(tier).toEqual([
      ['sharc.tier_report', undefined],
      ['sharc.tier_report', { cov: true, reset: true }],
      ['sharc.tier_report', undefined],
      ['sharc.tier_report', { cov: false }],
    ]);
    expect(window()?.tier).toEqual({ fast: true, cov: true, roots: [] });
  });

  it('restores a switch that was on, also when the window is refused', async () => {
    let cov = true;
    const call = async (method: string, params?: Record<string, unknown>) => {
      if (method === 'sharc.tier_report' && params && 'cov' in params) cov = Boolean(params.cov);
      return (method === 'sharc.tier_report' ? { cov, roots: [] } : { restarts: 1 }) as never;
    };
    const { stats } = emuWindowStats(base, call);
    await stats.clear();
    await expect(stats.stop()).rejects.toThrow(/restarted/);
    expect(cov).toBe(true);
  });

  it('turns the switch back off after a window that found it off, also on a refusal', async () => {
    let cov = false;
    const call = async (method: string, params?: Record<string, unknown>) => {
      if (method === 'sharc.tier_report' && params && 'cov' in params) cov = Boolean(params.cov);
      return (method === 'sharc.tier_report' ? { cov, roots: [] } : { restarts: 1 }) as never;
    };
    const { stats } = emuWindowStats(base, call);
    await stats.clear();
    expect(cov).toBe(true);
    await expect(stats.stop()).rejects.toThrow(/restarted/);
    expect(cov).toBe(false);
  });
});
