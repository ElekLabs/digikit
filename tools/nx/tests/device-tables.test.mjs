// The decision of a device file edit: which patch sets it changes, or that it is wide (tools/nx/device-tables.mjs).
import { describe, expect, it } from 'vitest';
import { changedSets, checkPatchSets, meetsSets, profileDigest } from '../device-tables.mjs';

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

describe('changedSets', () => {
  it('sees a comment-only edit as no change', () => {
    expect(changedSets(base, `# a note\n${base}\n# another`)).toEqual({ sets: [] });
  });

  it('names a set whose members changed', () => {
    expect(changedSets(base, file({ emulator: ['a', 'b'], device: ['a', 'b', 'c', 'd'] }))).toEqual({
      sets: ['device'],
    });
  });

  it('counts a reorder as a change of that set', () => {
    expect(changedSets(base, file({ emulator: ['b', 'a'], device: ['a', 'b', 'c'] }))).toEqual({ sets: ['emulator'] });
  });

  it('names an added set, which no record declares yet and so selects nothing', () => {
    const got = changedSets(base, file({ emulator: ['a', 'b'], device: ['a', 'b', 'c'], extra: ['a'] }));
    expect(got).toEqual({ sets: ['extra'] });
    expect(meetsSets(['emulator'], got.sets)).toBe(false);
  });

  it('names a removed set, which a record that still declares it must fail on', () => {
    const got = changedSets(base, file({ emulator: ['a', 'b'] }));
    expect(got).toEqual({ sets: ['device'] });
    expect(() => checkPatchSets({ patchSets: ['device'] }, ['emulator'], 'p/project.json')).toThrow(/names device/);
  });

  it('is wide when another table differs, with the sets alike or not', () => {
    expect(changedSets(base, file({ emulator: ['a', 'b'], device: ['a', 'b', 'c'] }, 'name = "n"'))).toEqual({
      wide: true,
    });
    expect(changedSets(base, file({ emulator: ['a'] }, 'name = "n"'))).toEqual({ wide: true });
  });

  it('is wide on a parse error and for a file without a base', () => {
    expect(changedSets(base, 'not [ toml')).toEqual({ wide: true });
    expect(changedSets('not [ toml', base)).toEqual({ wide: true });
    expect(changedSets(undefined, base)).toEqual({ wide: true });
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
