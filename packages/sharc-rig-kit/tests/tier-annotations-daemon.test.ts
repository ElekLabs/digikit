import { describe, expect, it } from 'vitest';
import { tierReportFromDaemon, tierSeries, type TierWire } from '../src/tier-annotations.ts';

const wire: TierWire = {
  fast: true,
  cov: true,
  roots: [
    {
      pc: 0x100,
      state: 'refused',
      reason: 'no loop',
      calls: 0,
      insns: 0,
      declined: {},
      decline_reasons: [],
      exits: [],
    },
    {
      pc: 0x200,
      state: 'built',
      reason: null,
      calls: 5,
      insns: 400,
      declined: { req: 2 },
      decline_reasons: [['req: R3', 2]],
      exits: [{ pc: 0x240, kind: 'guard', count: 3, insns: 30, gap_insns: 9 }],
    },
  ],
};

describe('the daemon report as series', () => {
  it('keeps refused roots with their reasons and exits with their sites', () => {
    const { annotations, metrics } = tierSeries(tierReportFromDaemon(wire));
    expect(metrics).toEqual([]);
    const row = (series: string, addr: number) => annotations.find((a) => a.series === series && a.addr === addr);
    expect(row('emu.sharc.tier', 0x100)?.fields).toMatchObject({ tier: 'refused', reason: 'no loop' });
    expect(row('emu.sharc.tier', 0x200)?.fields).toMatchObject({ tier: 'built', declined_req: 2 });
    expect(row('emu.sharc.tier.exit', 0x240)?.fields).toMatchObject({ root: 0x200, kind: 'guard', count: 3 });
  });

  it('is absent, with its reason, when the producer has no fast tier or no answer', () => {
    for (const none of [undefined, { fast: false, cov: false, roots: [] }]) {
      const { annotations, metrics } = tierSeries(tierReportFromDaemon(none));
      expect(annotations).toEqual([]);
      expect(metrics).toHaveLength(1);
      expect(metrics[0]).toMatchObject({ name: 'emu.sharc.tier' });
      expect(metrics[0]!.na_reason).toBeTruthy();
    }
  });
});
