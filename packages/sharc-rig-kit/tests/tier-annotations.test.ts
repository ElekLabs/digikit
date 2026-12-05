import { describe, expect, it } from 'vitest';
import { rigProfile } from '../src/profile.ts';
import { tierAnnotations, type TierReportData } from '../src/tier-annotations.ts';

const report: TierReportData = {
  roots: [
    {
      pc: 0x100,
      tier: 'built',
      calls: 5,
      insns: 400,
      declined: [{ kind: 'req', count: 2 }],
      declineReasons: [['req: R3', 2]],
      exits: [{ pc: 0x140, kind: 'stop', count: 3, insns: 30, gapInsns: 9 }],
    },
    { pc: 0x200, tier: 'refused', reason: 'no loop', calls: 0, insns: 0, declined: [], declineReasons: [], exits: [] },
  ],
};

describe('tier annotations', () => {
  it('maps a root, its declines and its exits to the documented fields', () => {
    expect(tierAnnotations(report)).toEqual([
      {
        cpu: 'sharc',
        series: 'emu.sharc.tier',
        addr: 0x100,
        fields: { tier: 'built', calls: 5, insns: 400, declined_req: 2 },
      },
      { cpu: 'sharc', series: 'emu.sharc.tier.decline', addr: 0x100, fields: { reason: 'req: R3', count: 2 } },
      {
        cpu: 'sharc',
        series: 'emu.sharc.tier.exit',
        addr: 0x140,
        fields: { root: 0x100, kind: 'stop', count: 3, insns: 30, gap_insns: 9 },
      },
      {
        cpu: 'sharc',
        series: 'emu.sharc.tier',
        addr: 0x200,
        fields: { tier: 'refused', reason: 'no loop', calls: 0, insns: 0 },
      },
    ]);
  });

  it('leaves annotations out of a profile that has none', () => {
    const run = { module: 'a/b', device: 'dt2' as const, caseName: 'g/c', blocks: 1 };
    expect(rigProfile(run, new Map(), 0)).not.toHaveProperty('annotations');
    expect(rigProfile(run, new Map(), 0, tierAnnotations(report))).toHaveProperty('annotations');
  });
});
