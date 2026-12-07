import { describe, expect, it } from 'vitest';
import { readF32, wordsHash } from '../src/analysis.ts';

describe('words', () => {
  it('hashes float32 words and reads them back from little-endian bytes', () => {
    const x = [0.5, -1.25, 3];
    const bytes = new Uint8Array(Float32Array.from(x).buffer);
    expect(readF32(bytes)).toEqual(x);
    expect(wordsHash(x)).toHaveLength(64);
    expect(wordsHash(x)).not.toBe(wordsHash([0.5, -1.25, 3.0000002]));
    expect(wordsHash(x)).toBe(wordsHash(readF32(bytes)));
  });
});
