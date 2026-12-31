import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, expect, test } from 'vitest';
import { compile } from '../../../../../../packages/script-lang/src/index.ts';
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
  previous: script('  return ctx.previous.copy();'),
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

function run(harness: Omit<MantraHarness, 'scriptVm'>): number {
  const card = mkdtempSync(join(tmpdir(), 'mantra-card-'));
  cards.push(card);
  // Without -Werror: `cc -MM` warns about the library.
  return buildMantra({ ...harness, scriptVm: SCRIPT_VM, options: { warnings: ['-Wall', '-Wextra'] } }).run({ args: [fixtures, card], timeoutMs: 60_000 }).status;
}

test('the files of the card become generators after the shipped ones', () => {
  expect(run({ driver: 'generator/script_reader-driver.c', folders: ['generator', 'settings'] })).toBe(0);
}, 120_000);

test('a track plays its saved script, follows a new file and keeps its setting without one', () => {
  expect(run({ driver: 'saved-scripts-driver.c', folders: ['', 'track', 'passes', 'generator', 'settings'] })).toBe(0);
}, 120_000);
