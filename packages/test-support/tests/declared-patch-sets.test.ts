import { describe, expect, it } from 'vitest';
import { patchSetOf } from '../src/rig/declared-patch-sets.ts';

describe('patchSetOf', () => {
  it('boots the declared set when a patchkit-live key carries *', () => {
    const env = { DIGI_DECLARED_PATCH_SETS: '*', DIGI_RECORD_PATCH_SETS: 'sample-tracks' };
    expect(patchSetOf(undefined, env)).toBe('sample-tracks');
  });

  it('throws instead of defaulting to emulator when the record declares several sets without it', () => {
    const env = { DIGI_DECLARED_PATCH_SETS: '*', DIGI_RECORD_PATCH_SETS: 'a,b' };
    expect(() => patchSetOf(undefined, env)).toThrow(/name the set/);
    expect(patchSetOf('a', env)).toBe('a');
  });

  it('defaults to emulator outside a task', () => {
    expect(patchSetOf(undefined, {})).toBe('emulator');
  });
});
