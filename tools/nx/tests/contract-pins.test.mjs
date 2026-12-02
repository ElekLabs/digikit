// The decision of the contract pins: a changed hash under the same version fails with the fix; a matching pin passes.
import { describe, expect, it } from 'vitest';
import { SURFACES, fnText, verdict } from '../contract-pins.mjs';

describe('contract pins', () => {
  const pin = { version: 1, sha256: 'a' };
  it('passes a matching pin and fails a changed surface with the fix', () => {
    expect(verdict(SURFACES.rpc, pin, { version: 1, sha256: 'a' })).toBeUndefined();
    expect(verdict(SURFACES.rpc, pin, { version: 1, sha256: 'b' })).toMatch(/RPC surface changed: bump SCHEMA_VERSION/);
  });
  it('takes a function with its nested braces', () => {
    expect(fnText('fn a() { if x { y } }\nfn b() { z }', 'a')).toBe('fn a() { if x { y } }');
  });
});
