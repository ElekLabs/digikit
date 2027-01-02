import { describe, expect, it } from 'vitest';
import type { Compiled } from '../src/emitter/compiled.ts';
import { writeFile } from '../src/file-writer.ts';
import { MAGIC, VERSION } from '../src/gen/isa.ts';
import { MAX_BYTES } from '../src/index.ts';
import { errorOf, inGenerate } from './source.ts';

describe('writeFile', () => {
  it('lays out the header, the functions, the params, the constants, the code and the text', () => {
    const program: Compiled = {
      description: 'd',
      params: [{ name: 'ab', min: 0, max: 1, def: 1, choices: ['x', 'y'] }],
      consts: [100000],
      fns: [{ nparams: 1, nregs: 3, code: [0x01020304], loops: [], calls: [], lists: [] }],
      entry: 0,
    };
    const bytes = writeFile(program);
    expect([...bytes]).toEqual(
      [
        [...new TextEncoder().encode(MAGIC), VERSION, 0],
        [0, 1, 0, 1, 0, 1, 0, 1, 0, 0, 0, 10],
        [0, 0, 1, 3],
        [0, 0, 0, 1, 0, 1, 0, 0],
        [0, 1, 134, 160],
        [1, 2, 3, 4],
        [100, 0, 97, 98, 0, 2, 120, 0, 121, 0],
      ].flat(),
    );
  });

  it('is refused by compile when it is longer than a script can be', () => {
    const pushes = 'let list = ints(1);' + 'list.push(1000);'.repeat(MAX_BYTES / 8);
    expect(errorOf(inGenerate(pushes)).kind).toBe('limit');
  });
});
