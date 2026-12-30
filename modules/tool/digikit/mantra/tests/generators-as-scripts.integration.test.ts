// spiral and gravity written in the generator language (scripts/) give the masks of their C versions, over a spread of lengths, passes and
// values. The C runs as the module's other host tests run it (mask-driver.c); the scripts run on the wasm build of the interpreter.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import os from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, test } from 'vitest';
import { compile, scriptVm } from '../../../../../packages/script-lang/src/index.ts';
import { compileHost } from './host-c.ts';

const WASM = join(import.meta.dirname, '../../../../../dist/script-vm-wasm/wasm32-unknown-unknown/release/script_vm_wasm.wasm');
const LENGTHS = [1, 5, 16, 31, 32, 64, 100, 128];
const PASSES = [0, 1, 2, 7, 63, 1000];
const DENSITIES = [0, 1, 4, 7, 16, 64, 128];
/** The second param of each: spiral's offset, gravity's map. */
const VARIANTS = { spiral: [0, 5, 127], gravity: [0, 1, 2] };

const directory = mkdtempSync(join(os.tmpdir(), 'mantra-scripts-'));
const binary = join(directory, 'mask');

beforeAll(() => compileHost(binary, 'mask-driver.c', ['generators.c', 'name_hash.c']));
afterAll(() => rmSync(directory, { recursive: true, force: true }));

/** The masks the module's C gives for one (generator, density, variant, pass, length). */
function fromC(generator: string, density: number, variant: number, pass: number, length: number): string {
  const args = [generator, density, variant, pass, length].map(String);
  const bits = execFileSync(binary, args, { encoding: 'utf8' });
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
