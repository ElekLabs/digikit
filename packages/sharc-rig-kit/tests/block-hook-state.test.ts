import { describe, expect, it } from 'vitest';
import { BLOCK_REGS, blockHookStateFailures } from '../src/context.ts';

const stacks = { in: [1, 0, 0, 1], out: [1, 0, 0, 1] };
const after = (regs: Record<string, number>) => ({ regs: { ...BLOCK_REGS, ...regs }, stacks });

describe('what the block hook must leave as it found it', () => {
  it('lets the dead arithmetic and compare flags change', () => {
    expect(blockHookStateFailures(BLOCK_REGS, after({ ASTATX: (BLOCK_REGS.ASTATX! ^ 0xff000012) >>> 0 }))).toEqual([]);
  });

  it('fails on a flag pin (bit 19), on MODE1 and on a stack depth', () => {
    expect(blockHookStateFailures(BLOCK_REGS, after({ ASTATX: (BLOCK_REGS.ASTATX! ^ (1 << 19)) >>> 0 }))).toHaveLength(
      1,
    );
    expect(blockHookStateFailures(BLOCK_REGS, after({ MODE1: BLOCK_REGS.MODE1! | 0x200000 }))).toHaveLength(1);
    expect(
      blockHookStateFailures(BLOCK_REGS, { regs: BLOCK_REGS, stacks: { in: [1, 0, 0, 1], out: [1, 1, 0, 1] } }),
    ).toHaveLength(1);
  });
});
