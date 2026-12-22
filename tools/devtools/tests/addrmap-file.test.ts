import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { NAMES_FORMAT, readAddrMap } from '../addrmap-file.ts';

let dir: string;
beforeEach(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'addrmap-file-'));
});
afterEach(() => fs.rmSync(dir, { recursive: true, force: true }));

const map = { entries: [{ name: '@aa' }, { name: 'dk_entry' }] };
const write = (text: string, names?: object) => {
  const file = path.join(dir, 'x.addrmap.json');
  fs.writeFileSync(file, text);
  if (names) fs.writeFileSync(path.join(dir, 'x.addrmap.names.json'), JSON.stringify(names));
  return file;
};
const sha = (text: string) => createHash('sha256').update(text).digest('hex');
const namesOf = (file: string) => readAddrMap<typeof map>(file).entries.map((e) => e.name);

describe('the names of an address map', () => {
  it('come back from the sidecar that belongs to the map', () => {
    const text = JSON.stringify(map);
    const file = write(text, { format: NAMES_FORMAT, map_sha256: sha(text), names: { '@aa': 'dkrt::gate' } });
    expect(namesOf(file)).toEqual(['dkrt::gate', 'dk_entry']);
  });

  it('stay canonical when the sidecar is missing or belongs to another build of the map', () => {
    expect(namesOf(write(JSON.stringify(map)))).toEqual(['@aa', 'dk_entry']);
    const file = write(JSON.stringify(map), {
      format: NAMES_FORMAT,
      map_sha256: sha('other'),
      names: { '@aa': 'dkrt::gate' },
    });
    expect(namesOf(file)).toEqual(['@aa', 'dk_entry']);
  });
});
