// The capabilities a source reads (tools/nx/capability-reads.mjs): the names read through the typed reader, and the forms no name can be told from.
import { describe, expect, it } from 'vitest';
import { capabilityReads } from '../capability-reads.mjs';

describe('capabilityReads', () => {
  it('names the capabilities read as a property, with or without an optional chain', () => {
    const got = capabilityReads("if (deviceProfile(d).capabilities.card !== 'x' || p.capabilities?.dsp === 'peer') {}");
    expect([...got.names].sort()).toEqual(['card', 'dsp']);
    expect(got.opaque).toEqual([]);
  });

  it('flags a table read in a form that names none: a destructuring, an index, the table passed on', () => {
    expect(capabilityReads('const { card } = profile.capabilities;').opaque).toHaveLength(1);
    expect(capabilityReads('profile.capabilities[name]').opaque).toHaveLength(1);
    expect(capabilityReads('show(profile.capabilities)').opaque).toHaveLength(1);
  });

  it('leaves a call, a key and a comment alone', () => {
    expect(capabilityReads('await rig.stats.capabilities();').opaque).toEqual([]);
    expect(capabilityReads('{ capabilities: { card: 1 } }').opaque).toEqual([]);
    expect(capabilityReads('// `[capabilities] dsp` of the device file').opaque).toEqual([]);
  });
});
