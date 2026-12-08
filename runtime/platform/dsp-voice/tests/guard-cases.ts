/** The words of the output guard's cases: what the guard must flag, as a fault kind (0: none, 1: Inf or NaN, 2: over 8.0 in magnitude). */
const finite = (k: number) => 0x3f000000 + k; // 0.5 and a little more: inside the bound
const block = (n: number, at: Record<number, number> = {}) => Array.from({ length: n }, (_, k) => at[k] ?? finite(k));

/** [name, words, expected fault kind]; 32 words is a mono block, 64 a stereo block (L, then R in the odd voice's buffer; the track layout only). */
export const GUARD_CASES: [string, number[], number][] = [
  ['no bad word', block(32), 0],
  ['all zero', block(32, Object.fromEntries(Array.from({ length: 32 }, (_, k) => [k, 0]))), 0],
  ['8.0 exactly', block(32, { 9: 0x41000000 }), 0],
  ['-8.0 exactly', block(32, { 20: 0xc1000000 }), 0],
  ['just over 8.0 in word 0', block(32, { 0: 0x41000001 }), 2],
  ['just over 8.0 in word 31', block(32, { 31: 0x41000001 }), 2],
  ['just under -8.0 in word 17', block(32, { 17: 0xc1000001 }), 2],
  ['100.0 in the middle', block(32, { 16: 0x42c80000 }), 2],
  ['+Inf in word 5', block(32, { 5: 0x7f800000 }), 1],
  ['-Inf in word 30', block(32, { 30: 0xff800000 }), 1],
  ['a negative NaN in word 31', block(32, { 31: 0xffc00000 }), 1],
  ['several: 8.5, -9.0 and a NaN', block(32, { 2: 0x41080000, 11: 0xc1100000, 23: 0x7fc00000 }), 1],
  ['several over the bound, none non-finite', block(32, { 3: 0x41080000, 28: 0xc1100000 }), 2],
  ['a stereo block, bad word 63 (the last of R)', block(64, { 63: 0x41000001 }), 2],
  ['a stereo block, bad word 32 (the first of R)', block(64, { 32: 0x7f800001 }), 1],
  ['a stereo block, none', block(64), 0],
];
