import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, onTestFinished, test } from 'vitest';
import { compile, scriptVm } from '../../../../../packages/script-lang/src/index.ts';
import { scriptVmWasm } from '../../../../../packages/script-lang/src/vm-wasm.ts';
import { passesFrom, type ComingInputs } from '../workbench/coming-passes';
import { buildMantra } from './build-harness';

/** The steps of the pass before, `hits` steps later, and one more. */
const SCRIPT = `param hits 0..length = 2;
fn generate(ctx: ctx) -> bools {
  let play = ctx.none();
  for s in 0..ctx.length { play[(s + hits) % ctx.length] = ctx.previous[s]; }
  play[ctx.pass % ctx.length] = true;
  return play;
}
`;

test('a script with ctx.previous gives the same passes on the device and on the page, also after an edit', async () => {
  const compiled = compile(SCRIPT);
  if (!compiled.ok) throw new Error(compiled.diagnostics[0]!.message);
  const folder = (name: string) => {
    const made = mkdtempSync(join(tmpdir(), name));
    onTestFinished(() => rmSync(made, { recursive: true, force: true }));
    return made;
  };
  const files = folder('mantra-scripts-');
  writeFileSync(join(files, 'previous.script'), compiled.bytes);
  const { lines } = buildMantra({
    driver: 'generator/previous-passes-driver.c',
    folders: ['', 'track', 'passes', 'generator', 'settings'],
    // The target of this test builds it.
    scriptVm: 'dist/mantra-script-vm/release/libmantra_script_vm.a',
    // Without -Werror: `cc -MM` warns about the library.
    options: { warnings: ['-Wall', '-Wextra'] },
  }).run({ args: [files, folder('mantra-card-')], timeoutMs: 60_000 });
  const device = lines.map(Number);
  const vm = await scriptVm(scriptVmWasm());
  const mask = (steps: number) => Uint8Array.from({ length: 16 }, (_, byte) => (steps >> (8 * byte)) & (byte < 2 ? 0xff : 0));
  const bits = (steps: Uint8Array) => (steps[0]! | (steps[1]! << 8)) & 0xfff;
  /** The page's passes from the pass `pass`, which plays `steps`. */
  const page = (pass: number, steps: number, hits: number, count: number) => {
    const inputs: ComingInputs = {
      scriptHash: 1,
      track: 0,
      length: 12,
      values: [hits],
      trigs: mask(0xff),
      now: { pass, mask: mask(steps), scriptHash: 1 },
    };
    return passesFrom(vm, compiled.bytes, inputs, count).masks.map(bits);
  };
  const before = page(0, device[0]!, 1, 4);
  expect(device.slice(0, 4)).toEqual(before);
  expect(device.slice(3)).toEqual(page(3, before[3]!, 2, 5));
  expect(new Set(device).size).toBe(8);
}, 120_000);
