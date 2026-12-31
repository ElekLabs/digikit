import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, expect, test } from 'vitest';
import { compile, scriptVm } from '../../../../../../packages/script-lang/src/index.ts';
import { scriptVmWasm } from '../../../../../../packages/script-lang/src/vm-wasm.ts';
import { passesFrom, type ComingInputs } from '../../workbench/coming-passes.ts';
import { buildMantra, type MantraHarness } from '../build-harness.ts';

/** The real reader and interpreter. The target of this test builds `script-vm-host`. */
const SCRIPT_VM = 'dist/mantra-script-vm/release/libmantra_script_vm.a';

const script = (body: string): string => `param hits 0..length = 2;
fn generate(ctx: ctx) -> bools {
${body}
}
`;

const SCRIPTS = {
  /** The first `hits` trigs. */
  first: script(`  let play = ctx.none();
  let n = 0;
  for s in 0..ctx.length {
    if ctx.trigs[s] && n < hits { play[s] = true; n += 1; }
  }
  return play;`),
  /** The last `hits` steps. */
  last: script(`  let play = ctx.none();
  for s in 0..ctx.length { play[s] = s + hits >= ctx.length; }
  return play;`),
  /** The steps of the pass before, `hits` steps later, and one more. */
  previous: script(`  let play = ctx.none();
  for s in 0..ctx.length { play[(s + hits) % ctx.length] = ctx.previous[s]; }
  play[ctx.pass % ctx.length] = true;
  return play;`),
  /** The first trigs, with a second param. */
  two: `param shift 0..8 = 0;
${script('  return ctx.none();')}`,
};

const fixtures = mkdtempSync(join(tmpdir(), 'mantra-scripts-'));
const cards: string[] = [];

beforeAll(() => {
  for (const [name, source] of Object.entries(SCRIPTS)) {
    const compiled = compile(source);
    if (!compiled.ok) throw new Error(`${name}: ${compiled.diagnostics[0]!.message}`);
    writeFileSync(join(fixtures, `${name}.script`), compiled.bytes);
    writeFileSync(join(fixtures, `${name}.gen`), source);
  }
});
afterAll(() => {
  for (const dir of [fixtures, ...cards]) rmSync(dir, { recursive: true, force: true });
});

function run(harness: Omit<MantraHarness, 'scriptVm'>): { status: number; lines: string[] } {
  const card = mkdtempSync(join(tmpdir(), 'mantra-card-'));
  cards.push(card);
  // Without -Werror: `cc -MM` warns about the library.
  return buildMantra({ ...harness, scriptVm: SCRIPT_VM, options: { warnings: ['-Wall', '-Wextra'] } }).run({ args: [fixtures, card], timeoutMs: 60_000 });
}

test('the files of the card become generators after the shipped ones', () => {
  expect(run({ driver: 'generator/script_reader-driver.c', folders: ['generator', 'settings'] }).status).toBe(0);
}, 120_000);

test('a track plays its saved script, follows a new file and keeps its setting without one', () => {
  expect(run({ driver: 'saved-scripts-driver.c', folders: ['', 'track', 'passes', 'generator', 'settings'] }).status).toBe(0);
}, 120_000);

test('a script with ctx.previous gives the same passes on the device and on the page, also after an edit', async () => {
  const { lines } = run({ driver: 'generator/previous-passes-driver.c', folders: ['', 'track', 'passes', 'generator', 'settings'] });
  const device = lines.map(Number);
  const compiled = compile(SCRIPTS.previous);
  if (!compiled.ok) throw new Error(compiled.diagnostics[0]!.message);
  const vm = await scriptVm(scriptVmWasm());
  const mask = (steps: number) => Uint8Array.from({ length: 16 }, (_, byte) => (steps >> (8 * byte)) & (byte < 2 ? 0xff : 0));
  const bits = (steps: Uint8Array) => (steps[0]! | (steps[1]! << 8)) & 0xfff;
  /** The page's passes from the pass `pass`, which plays `steps`. */
  const page = (pass: number, steps: number, hits: number, count: number) => {
    const inputs: ComingInputs = {
      script: 1,
      track: 0,
      length: 12,
      values: [hits],
      trigs: mask(0xff),
      now: { pass, heard: true, mask: mask(steps), script: 1 },
    };
    return passesFrom(vm, compiled.bytes, inputs, count).masks.map(bits);
  };
  const before = page(0, device[0]!, 1, 4);
  expect(device.slice(0, 4)).toEqual(before);
  expect(device.slice(3)).toEqual(page(3, before[3]!, 2, 5));
  expect(new Set(device).size).toBe(8);
}, 120_000);
