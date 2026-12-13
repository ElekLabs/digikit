// The decision of a device file edit: which patch sets it changes, or that it is wide (tools/nx/device-tables.mjs).
import { describe, expect, it } from 'vitest';
import {
  capabilitiesOf,
  changedSets,
  checkCapabilities,
  checkPatchSets,
  meetsSets,
  profileDigest,
} from '../device-tables.mjs';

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
    expect(changedSets(base, `# a note\n${base}\n# another`)).toEqual({ sets: [], capabilities: [] });
  });

  it('names a set whose members changed', () => {
    expect(changedSets(base, file({ emulator: ['a', 'b'], device: ['a', 'b', 'c', 'd'] }))).toEqual({
      sets: ['device'],
      capabilities: [],
    });
  });

  it('counts a reorder as a change of that set', () => {
    expect(changedSets(base, file({ emulator: ['b', 'a'], device: ['a', 'b', 'c'] }))).toEqual({
      sets: ['emulator'],
      capabilities: [],
    });
  });

  it('names an added set, which no record declares yet and so selects nothing', () => {
    const got = changedSets(base, file({ emulator: ['a', 'b'], device: ['a', 'b', 'c'], extra: ['a'] }));
    expect(got).toEqual({ sets: ['extra'], capabilities: [] });
    expect(meetsSets(['emulator'], got.sets)).toBe(false);
  });

  it('names a removed set, which a record that still declares it must fail on', () => {
    const got = changedSets(base, file({ emulator: ['a', 'b'] }));
    expect(got).toEqual({ sets: ['device'], capabilities: [] });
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

describe('changed capabilities', () => {
  const caps = (words) =>
    `[capabilities]\n${Object.entries(words)
      .map(([k, v]) => `${k} = "${v}"`)
      .join('\n')}\n`;
  const withCaps = (words, sets = { emulator: ['a'] }) => `${caps(words)}${file(sets)}`;
  const was = withCaps({ dsp: 'sharc', card: 'slots' });

  it('names the capability whose word changed, added or removed, and no patch set', () => {
    expect(changedSets(was, withCaps({ dsp: 'peer', card: 'slots' }))).toEqual({ sets: [], capabilities: ['dsp'] });
    expect(changedSets(was, withCaps({ dsp: 'sharc', card: 'slots', stock_drive: 'stock' }))).toEqual({
      sets: [],
      capabilities: ['stock_drive'],
    });
    expect(changedSets(was, withCaps({ dsp: 'sharc' }))).toEqual({ sets: [], capabilities: ['card'] });
  });

  it('names the sets and the capabilities of one edit, and stays wide for any other table', () => {
    expect(changedSets(was, withCaps({ dsp: 'peer', card: 'slots' }, { emulator: ['a', 'b'] }))).toEqual({
      sets: ['emulator'],
      capabilities: ['dsp'],
    });
    expect(changedSets(was, `${withCaps({ dsp: 'sharc', card: 'slots' })}[limits]\nx = 1\n`)).toEqual({ wide: true });
  });

  it('moves the profile digest, which the keys follow', () => {
    expect(profileDigest(was)).not.toBe(profileDigest(withCaps({ dsp: 'peer', card: 'slots' })));
  });

  it('gives every record the capabilities the harness reads, besides its own', () => {
    expect(capabilitiesOf({})).toEqual(['card', 'dsp']);
    expect(capabilitiesOf({ capabilities: ['stock_drive'] })).toEqual(['card', 'dsp', 'stock_drive']);
    expect(meetsSets(capabilitiesOf({}), ['seal'])).toBe(false);
  });

  it('refuses a name no device file has and a malformed list', () => {
    const known = ['card', 'dsp'];
    expect(() => checkCapabilities({ capabilities: ['seal'] }, known, 'p')).toThrow(/names seal/);
    expect(() => checkCapabilities({ capabilities: ['dsp', 'dsp'] }, known, 'p')).toThrow(/unique/);
    expect(() => checkCapabilities({ capabilities: ['dsp'] }, known, 'p')).not.toThrow();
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

describe('changedSets of a capability edit by who reads it', () => {
  const caps = (words) =>
    file(
      { emulator: ['a'] },
      `[capabilities]\n${Object.entries(words)
        .map(([k, v]) => `${k} = "${v}"`)
        .join('\n')}\n`,
    );
  // the reader of a table after `[capabilities]` would swallow [patch_sets]; keep the tables apart
  const text = (words) => `${caps(words).replace(/\[patch_sets\][^]*/, '')}\n[patch_sets]\nemulator = ["a"]\n`;
  const was = text({ stock_drive: 'none', tsonly: 'a' });
  const rust = (name) => name === 'stock_drive';

  it('narrows a capability that only the typed TypeScript reader reads', () => {
    expect(changedSets(was, text({ stock_drive: 'none', tsonly: 'b' }), rust)).toEqual({
      sets: [],
      capabilities: ['tsonly'],
    });
  });

  it('keeps a capability that Rust, C or Python code reads wide', () => {
    expect(changedSets(was, text({ stock_drive: 'stock', tsonly: 'a' }), rust)).toEqual({ wide: true });
    expect(changedSets(was, text({ stock_drive: 'stock', tsonly: 'b' }), rust)).toEqual({ wide: true });
  });
});
