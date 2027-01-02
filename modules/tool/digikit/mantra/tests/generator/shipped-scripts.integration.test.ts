// The scripts that mantra ships, on the wasm interpreter. spiral and gravity give the steps that their
// C versions gave (c-steps.txt), and wander keeps its rules.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, test } from 'vitest';
import { compile, scriptVm } from '../../../../../../packages/script-lang/src/index.ts';

const WASM = join(import.meta.dirname, '../../../../../../dist/script-vm-wasm/wasm32-unknown-unknown/release/script_vm_wasm.wasm');

async function loaded(name: string) {
  const compiled = compile(readFileSync(join(import.meta.dirname, `../../scripts/${name}.gen`), 'utf8'));
  if (!compiled.ok) throw new Error(compiled.diagnostics[0]!.message);
  const vm = await scriptVm(new Uint8Array(readFileSync(WASM)));
  expect(vm.load(compiled.bytes)).toBeNull();
  return vm;
}

/** FNV-1a of the step strings. */
const hashOf = (text: string) => {
  let hash = 0x811c9dc5;
  for (const byte of Buffer.from(text)) hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
  return hash.toString(16).padStart(8, '0');
};

/** Lines of `generator length variant density=hash...`. */
const C_STEPS = readFileSync(join(import.meta.dirname, 'c-steps.txt'), 'utf8')
  .split('\n')
  .filter((line) => line !== '' && !line.startsWith('#'))
  .map((line) => line.split(' '));

test.each(['gravity', 'spiral'])('%s gives the steps of the C version in passes 0 to 40', async (generator) => {
  const vm = await loaded(generator);
  const wrong: string[] = [];
  let cases = 0;
  for (const [, length, variant, ...densities] of C_STEPS.filter((row) => row[0] === generator)) {
    for (const [density, hash] of densities.map((d) => d.split('='))) {
      let steps = '';
      for (let pass = 0; pass <= 40; pass++) {
        const run = vm.run({ pass, length: Number(length), params: [Number(density), Number(variant)] });
        if (!('steps' in run)) throw new Error(run.error);
        steps += run.steps;
      }
      cases++;
      if (hashOf(steps) !== hash) wrong.push(`length ${length} variant ${variant} density ${density}`);
    }
  }
  expect(cases).toBeGreaterThan(0);
  expect(wrong).toEqual([]);
});

describe('wander', () => {
  const PASSES_PLAYED = Array.from({ length: 32 }, (_, pass) => pass);
  const trigsOf = (length: number) => Array.from({ length }, (_, s) => (s % 3 === 0 || s % 7 === 1 ? 'x' : '.')).join('');

  /** The steps of each pass for the params [hits, change, loop, variation]. */
  async function play(length: number, params: number[], passes: number[] = PASSES_PLAYED): Promise<string[]> {
    const vm = await loaded('wander');
    return passes.map((pass) => {
      const run = vm.run({ pass, length, params, trigs: trigsOf(length) });
      if (!('steps' in run)) throw new Error(run.error);
      return run.steps;
    });
  }
  const moved = (passes: string[]) => passes.slice(1).reduce((n, now, i) => n + [...now].filter((c, s) => c !== passes[i]![s]).length, 0);

  test.each([16, 64, 128])('plays exactly Hits of the programmed trigs, or all of fewer, at %i steps', async (length) => {
    const trigs = trigsOf(length);
    for (const hits of [0, 1, 4, 128]) {
      for (const now of await play(length, [hits, 100, 0, 3])) {
        const played = [...now].flatMap((c, s) => (c === 'x' ? [s] : []));
        expect(played.every((s) => trigs[s] === 'x'), now).toBe(true);
        expect(played.length).toBe(Math.min(hits, [...trigs].filter((c) => c === 'x').length));
      }
    }
  });

  test('Change 0 never moves the choice, and more of it moves more', async () => {
    const [still, some, most] = await Promise.all([0, 25, 100].map(async (change) => moved(await play(64, [8, change, 0, 0]))));
    expect(still).toBe(0);
    expect(some).toBeGreaterThan(0);
    expect(most).toBeGreaterThan(some!);
  });

  test('Loop repeats the sequence, and Variation picks another', async () => {
    const looped = await play(32, [8, 100, 4, 0]);
    expect(looped.slice(4, 8)).toEqual(looped.slice(0, 4));
    expect(new Set(looped.slice(0, 4)).size).toBeGreaterThan(1);
    expect(await play(32, [8, 100, 4, 1])).not.toEqual(looped);
  });
});
