// The script versions of spiral and gravity (scripts/) give the same steps as the C versions.
// Also the rules of wander, the script that the module ships. Scripts run on the wasm interpreter.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { CHarness } from '../../../../../../packages/test-support/src/c-harness.ts';
import { beforeAll, describe, expect, test } from 'vitest';
import { compile, scriptVm } from '../../../../../../packages/script-lang/src/index.ts';
import { buildMantra } from '../build-harness.ts';

const WASM = join(import.meta.dirname, '../../../../../../dist/script-vm-wasm/wasm32-unknown-unknown/release/script_vm_wasm.wasm');
const LENGTHS = [1, 5, 16, 31, 32, 64, 100, 128];
const PASSES = [0, 1, 2, 7, 63, 1000];
const DENSITIES = [0, 1, 4, 7, 16, 64, 128];
/** The second param of each: spiral's offset, gravity's map. */
const VARIANTS = { spiral: [0, 5, 127], gravity: [0, 1, 2] };

let mask: CHarness;

beforeAll(() => {
  mask = buildMantra({ driver: 'generator/mask-driver.c', folders: ['generator'] });
});

/** The steps of the module's C for one set of arguments. */
function fromC(generator: string, density: number, variant: number, pass: number, length: number): string {
  const args = [generator, density, variant, pass, length].map(String);
  const bits = mask.run({ args }).stdout;
  return Array.from({ length }, (_, s) => (bits[s] === '1' ? 'x' : '.')).join('');
}

describe.each(Object.entries(VARIANTS))('%s as a script', (generator, variants) => {
  test.each(LENGTHS)('gives the C masks at %i steps', async (length) => {
    const compiled = compile(readFileSync(join(import.meta.dirname, `scripts/${generator}.gen`), 'utf8'));
    const vm = await scriptVm(new Uint8Array(readFileSync(WASM)));
    const refused = vm.load((compiled as Extract<typeof compiled, { ok: true }>).bytes);
    expect({ diagnostics: compiled.diagnostics, refused }).toEqual({ diagnostics: [], refused: null });
    const wrong: string[] = [];
    for (const density of DENSITIES) {
      for (const variant of variants) {
        for (const pass of PASSES) {
          const script = vm.run({ pass, length, params: [density, variant] });
          const c = fromC(generator, density, variant, pass, length);
          if (!('steps' in script) || script.steps !== c) {
            wrong.push(`density ${density} variant ${variant} pass ${pass}: ${JSON.stringify(script)} want ${c}`);
          }
        }
      }
    }
    expect(wrong).toEqual([]);
  });
});

describe('wander', () => {
  const PASSES_PLAYED = Array.from({ length: 32 }, (_, pass) => pass);
  const trigsOf = (length: number) => Array.from({ length }, (_, s) => (s % 3 === 0 || s % 7 === 1 ? 'x' : '.')).join('');

  /** The steps of each pass for the params [hits, change, loop, variation]. */
  async function play(length: number, params: number[], passes: number[] = PASSES_PLAYED): Promise<string[]> {
    const compiled = compile(readFileSync(join(import.meta.dirname, '../../generators/wander/generate.gen'), 'utf8'));
    const vm = await scriptVm(new Uint8Array(readFileSync(WASM)));
    expect(vm.load((compiled as Extract<typeof compiled, { ok: true }>).bytes)).toBeNull();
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
