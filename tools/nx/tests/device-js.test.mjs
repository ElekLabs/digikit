// The type-stripped build behind the device-js targets: runtime code stays, types and comments go, and an edit that leaves the JavaScript alone gives the same text.
import { describe, expect, it } from 'vitest';
import { bundle, sameProgram, strip } from '../device-js.mjs';

describe('strip', () => {
  it('removes types and keeps runtime code', () => {
    const out = strip('a.ts', 'import type { T } from "./t";\nexport const f = (x: number): T => x + 1;\n');
    expect(out).not.toContain('number');
    expect(out).not.toContain('import');
    expect(out).toContain('x + 1');
  });
  it('gives the same text for a type-only or comment-only edit', () => {
    const before = 'export const f = (x: number) => x; // one\n';
    expect(sameProgram('a.ts', before, 'export const f = (x: number | string) => x as never; /* two */\n')).toBe(true);
    expect(sameProgram('a.ts', before, 'export const f = (x: number) => x + 1;\n')).toBe(false);
  });
  it('gives the empty text for a declaration file, which has no JavaScript to emit', () => {
    for (const name of ['a.d.ts', 'a.d.mts', 'a.d.cts']) expect(strip(name, 'export type A = 1;\n')).toBe('');
  });
});
