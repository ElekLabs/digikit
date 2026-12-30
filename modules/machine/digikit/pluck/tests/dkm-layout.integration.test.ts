import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

// The packed .dkm of this machine, read from dist/modules/dt2/pluck.dkm (the `pack` target): its DSP section layout (finding 32). The numbers are this machine's
// own (the entry points, the state of 16 voices, the one import); other machines are covered by the patchkit pack tests with a fixture.
const root = join(import.meta.dirname, '../../../../..');

/** The 24-bit hash of a run-time machine's global id `<module id>:<machine id>`: the low 24 bits of FNV-1a 32 (register.rs). */
function machineHash(id: string): number {
  let h = 0x811c9dc5;
  for (const b of Buffer.from(id)) h = Math.imul(h ^ b, 0x01000193) >>> 0;
  return h & 0xffffff;
}

test('the DSP section of the packed pluck holds one voice type with its entry points, state and import, and no ranges', () => {
  const dkm = readFileSync(join(root, 'dist/modules/dt2/pluck.dkm'));
  const start = dkm.readUInt32BE(0x98);
  const section = dkm.subarray(start, start + dkm.readUInt32BE(0x9c));
  expect(section.readUInt32BE(0)).toBe(0x444b4453);

  const imports = Array.from({ length: section.readUInt32BE(0x28) }, (_, i) => {
    const at = section.readUInt32BE(0x24) + 32 * i;
    return section.toString('latin1', at, at + 32).replace(/\0.*$/s, '');
  });
  expect(imports).toContain('_dv_exp2');

  expect(section.readUInt32BE(0x30)).toBe(1);
  const voice = section.readUInt32BE(0x2c);
  expect(section.readUInt32BE(voice) >>> 8).toBe(machineHash('digikit/pluck:pluck'));
  expect({
    entry: section.readUInt32BE(voice + 4),
    noteOn: section.readUInt32BE(voice + 8),
    stateBytes: section.readUInt32BE(voice + 12),
    clearBytes: section.readUInt32BE(voice + 16),
    voices: section.readUInt32BE(voice + 52),
  }).toEqual({ entry: 0x3b6, noteOn: 0x1ee, stateBytes: 16512, clearBytes: 16512, voices: 16 });
  // the module declares its knobs in tables, and the DSP file carries no ranges
  expect(Array.from({ length: 8 }, (_, k) => section.readUInt32BE(voice + 20 + 4 * k))).toEqual(Array.from({ length: 8 }, () => 0));
});
