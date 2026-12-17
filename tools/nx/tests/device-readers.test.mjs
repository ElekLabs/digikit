// The decision of a device file edit by table: which edits only helpers with their own readers see (tools/nx/device-readers.mjs).
import { describe, expect, it } from 'vitest';
import { changedTables } from '../device-tables.mjs';
import { deviceFileReaders, readersOfTables } from '../device-readers.mjs';

const text = (views, extra = '') => `
[device]
short = "x1"
${extra}
[ui]
brain_ptr = 1
[ui.views]
${views}
[patch_sets]
emulator = ["a"]
`;
const base = text('settings = 16');
const index = { ui: ['packages/test-support/src/boot-window.ts', 'packages/test-support/src/sound-menu.ts'] };

describe('changedTables', () => {
  it('names the table whose value changed, not its parents', () => {
    expect(changedTables(base, text('settings = 17'))).toEqual(['ui.views']);
    expect(changedTables(base, text('settings = 16\nhelp = 3'))).toEqual(['ui.views']);
  });
  it('puts a scalar of a table in that table, and a root key in the root', () => {
    expect(changedTables(base, base.replace('brain_ptr = 1', 'brain_ptr = 2'))).toEqual(['ui']);
    expect(changedTables(base, base.replace('short = "x1"', 'short = "x2"'))).toEqual(['device']);
    expect(changedTables(base, `top = 1\n${base}`)).toEqual(['']);
  });
  it('sees a table added or removed as one path, and a patch set edit as patch_sets', () => {
    expect(changedTables(base, `${base}\n[ui.machine_list]\nvptr = 5\n`)).toEqual(['ui.machine_list']);
    expect(changedTables(base, base.replace('["a"]', '["a", "b"]'))).toEqual(['patch_sets']);
  });
  it('is empty for a comment, and undefined for a new file or a parse error', () => {
    expect(changedTables(base, `# note\n${base}`)).toEqual([]);
    expect(changedTables(undefined, base)).toBeUndefined();
    expect(changedTables(base, 'not [ toml')).toBeUndefined();
  });
});

describe('readersOfTables', () => {
  it('gives the readers of the root when every table has them', () => {
    expect(readersOfTables(['ui.views', 'ui'], index)).toEqual(index.ui);
  });
  it('stays wide for a table nobody is known to read alone, an empty edit, or the root', () => {
    expect(readersOfTables(['ui.views', 'emulator'], index)).toBeUndefined();
    expect(readersOfTables(['chain.bus'], index)).toBeUndefined();
    expect(readersOfTables([], index)).toBeUndefined();
    expect(readersOfTables([''], index)).toBeUndefined();
    expect(readersOfTables(['ui'], { ui: [] })).toBeUndefined();
  });
  it('stays wide when a reader is no foundation: its importers would have to run', () => {
    expect(readersOfTables(['ui.views'], index, (f) => f.endsWith('boot-window.ts'))).toBeUndefined();
    expect(readersOfTables(['ui.views'], index, () => true)).toEqual(index.ui);
  });
});

describe('deviceFileReaders', () => {
  it('narrows a [ui.views] edit and keeps a [ui.views] plus patch set edit wide', () => {
    expect(deviceFileReaders(base, text('settings = 17'), index)).toEqual(index.ui);
    expect(deviceFileReaders(base, text('settings = 17').replace('["a"]', '["b"]'), index)).toBeUndefined();
  });
  it('keeps a new file wide', () => {
    expect(deviceFileReaders(undefined, base, index)).toBeUndefined();
  });
});
