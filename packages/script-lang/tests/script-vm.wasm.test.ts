// The seam contract of the interpreter (packages/script-vm/tests/script-vm.contract.test.json) on the wasm build. The host build runs the
// same cases over the same bytes (packages/script-vm/tests/conformance.rs).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import { MAX_LIST } from '../src/gen/limits.ts';
import { scriptVm } from '../src/script-vm.ts';

interface Case {
  script: string;
  length: number;
  track?: number;
  params?: number[];
  trigs?: string;
  previous?: string;
  passes?: string[];
  passCount?: number;
  checksum?: number;
  error?: string;
}

const WASM = join(
  import.meta.dirname,
  '../../../dist/script-vm-wasm/wasm32-unknown-unknown/release/script_vm_wasm.wasm',
);
const tables = join(import.meta.dirname, '../../script-vm/tests');
const { cases } = JSON.parse(readFileSync(join(tables, 'script-vm.contract.test.json'), 'utf8')) as { cases: Case[] };
const bytecode = JSON.parse(readFileSync(join(tables, 'script-vm.bytecode.json'), 'utf8')) as Record<string, string>;

/** The fold of finding 247 over the steps of one pass. */
const checksum = (steps: string) =>
  [...steps].reduce((h, c, s) => (Math.imul(h, 31) + (c === 'x' ? s + 1 : 0)) & 0xffffff, 0);

/** What the interpreter gives for a case, in the shape of the case's expectation. */
async function outcome(c: Case) {
  const vm = await scriptVm(new Uint8Array(readFileSync(WASM)));
  const refused = vm.load(Buffer.from(bytecode[c.script]!, 'hex'));
  if (refused) return { error: refused };
  const { length, track, params, trigs } = c;
  let previous = c.previous;
  const passes: string[] = [];
  // a case that expects an error names no passes: one run shows it
  for (let pass = 0; pass < (c.passes?.length ?? c.passCount ?? 1); pass++) {
    const result = vm.run({ pass, length, track, params, trigs, previous });
    if ('error' in result) return result;
    previous = result.steps;
    passes.push(previous);
  }
  return c.checksum === undefined ? { passes } : { checksum: checksum(previous!) };
}

const fresh = async () => scriptVm(new Uint8Array(readFileSync(WASM)));
const loaded = (name: string) => Buffer.from(bytecode[name]!, 'hex');

test('a file longer than a script can be is refused and leaves the loaded one', async () => {
  const vm = await fresh();
  expect(vm.load(loaded('thirds'))).toBeNull();
  const before = vm.run({ pass: 0, length: 16 });
  expect(vm.load(new Uint8Array(64 * 1024).fill(0xff))).toBe('bad-file');
  expect(vm.run({ pass: 0, length: 16 })).toEqual(before);
});

test.each([0, -1, MAX_LIST + 1, 1.5])('a run of %s steps is refused', async (length) => {
  const vm = await fresh();
  vm.load(loaded('thirds'));
  expect(() => vm.run({ pass: 0, length })).toThrow(RangeError);
});

test.each(cases.map((c) => [`${c.script}, ${c.length} steps`, c] as const))('%s', async (_, c) => {
  const { error, passes, checksum: sum } = c;
  expect(await outcome(c)).toEqual(error ? { error } : passes ? { passes } : { checksum: sum });
});
