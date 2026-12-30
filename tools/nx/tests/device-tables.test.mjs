// The profile digest and patch sets of a device file (tools/nx/device-tables.mjs).
import { describe, expect, it } from 'vitest';
import { checkPatchSets, profileDigest } from '../device-tables.mjs';

const file = (sets, extra = '') => `
[device]
short = "x1"
${extra}
[patch_sets]
${Object.entries(sets)
  .map(([name, ids]) => `${name} = [${ids.map((id) => `"${id}"`).join(', ')}]`)
  .join('\n')}
`;
const base = file({ emulator: ['a', 'b'], device: ['a', 'b', 'c'] });

describe('checkPatchSets', () => {
  it('fails a record that still declares a removed set', () => {
    expect(() => checkPatchSets({ patchSets: ['device'] }, ['emulator'], 'p/project.json')).toThrow(/names device/);
  });
});

describe('profileDigest', () => {
  it('ignores the patch sets, comments and key order, and sees any other table', () => {
    const a = profileDigest(base);
    expect(profileDigest(file({ emulator: ['z'] }))).toBe(a);
    expect(profileDigest(`# c\n${base}`)).toBe(a);
    expect(profileDigest(file({ emulator: ['a'] }, 'name = "n"'))).not.toBe(a);
  });
});
