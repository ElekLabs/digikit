import { compile, scriptVm } from '../../../../../packages/script-lang/src/index';
import { scriptVmWasm } from '../../../../../packages/script-lang/src/vm-wasm';
import { expect, test } from 'vitest';
import { playingSteps } from '../workbench/steps';
import { EXAMPLE } from '../workbench/script-editor/example';
import { passUpTo } from '../workbench/script-editor/preview-passes';

test('the starting script plays on the interpreter the page carries', async () => {
  const compiled = compile(EXAMPLE);
  if (!compiled.ok) throw new Error(compiled.diagnostics[0]!.message);
  expect(compiled.diagnostics).toEqual([]);
  const vm = await scriptVm(scriptVmWasm());
  expect(vm.load(compiled.bytes)).toBeNull();
  const trigs = Array.from({ length: 16 }, (_, step) => step % 4 === 0);
  const inputs = { length: 16, trigs, params: [100, 4] };
  const made = Array.from({ length: 8 }, (_, number) => passUpTo((run) => vm.run(run), inputs, number));
  // every trig is kept
  expect(made.map(({ failure }) => failure)).toEqual(Array(8).fill(undefined));
  expect(made.map(({ pass }) => playingSteps(pass!.mask, 16))).toEqual(Array.from({ length: 8 }, () => [1, 5, 9, 13]));
});
