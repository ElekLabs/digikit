// The compiler's worst case against the limits the interpreter enforces: what it lets pass without a word runs, and what it warns about
// fails from where it says.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import { compile, scriptVm } from '../src/index.ts';
import { chain, inGenerate } from './source.ts';

const WASM = join(
  import.meta.dirname,
  '../../../dist/script-vm-wasm/wasm32-unknown-unknown/release/script_vm_wasm.wasm',
);

async function loaded(source: string) {
  const result = compile(source);
  if (!result.ok) throw new Error(JSON.stringify(result.diagnostics));
  const vm = await scriptVm(new Uint8Array(readFileSync(WASM)));
  expect(vm.load(result.bytes)).toBeNull();
  const ran = (length: number) => {
    const run = vm.run({ pass: 0, length });
    return 'error' in run ? run.error : 'ran';
  };
  return { diagnostics: result.diagnostics, ran };
}

// 9999 turns after the first and 10000 calls: one unit short of the budget
const loop = (calls: string) => inGenerate(`for i in 0..10000 { g(); } ${calls}`, 'fn g() { }\n');

test('a run of exactly its budget is made without a warning, one call more is warned about and fails', async () => {
  const at = await loaded(loop('g();'));
  expect([at.diagnostics, at.ran(16)]).toEqual([[], 'ran']);
  const past = await loaded(loop('g(); g();'));
  expect([past.diagnostics.map((d) => d.kind), past.ran(16)]).toEqual([['turns'], 'budget']);
});

test('a run is made as deep as calls may go', async () => {
  expect((await loaded(chain(32))).ran(16)).toBe('ran');
});

// seven lists of 128 and one of 58 items are 970 words; the two inputs and the result add 3 x (2 + the track's length)
test('lists fill the memory on the last track length the warning leaves out, and fail on the one it names', async () => {
  const script = await loaded(inGenerate('for i in 0..7 { let a = ints(128); } let b = ints(58);'));
  expect(script.diagnostics.map((d) => d.message)).toEqual([expect.stringMatching(/^on a track of 17 steps or more,/)]);
  expect([script.ran(16), script.ran(17)]).toEqual(['ran', 'memory']);
});
