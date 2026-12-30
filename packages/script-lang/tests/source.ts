// Small scripts for the unit tests, and where a compile of one fails.
import { expect } from 'vitest';
import { compile } from '../src/index.ts';

/** A script whose `generate` has the statements `body` and returns a new list. */
export const inGenerate = (body: string, top = '') =>
  `${top}fn generate(ctx: ctx) -> bools {\n${body}\nreturn ctx.none();\n}`;

/** The bytes of a script that compiles. */
export function bytesOf(source: string): Uint8Array {
  const result = compile(source);
  if (!result.ok) throw new Error(JSON.stringify(result.diagnostics));
  return result.bytes;
}

/** The first error of `source`: its kind, and the source text at the place it names. */
export function errorOf(source: string): { kind: string; at: string } {
  const result = compile(source);
  if (result.ok) return expect.fail('the script compiles');
  const [error] = result.diagnostics;
  return { kind: error!.kind, at: source.slice(error!.start, error!.end) };
}

/** A script whose calls go `deep` deep. */
export function chain(deep: number): string {
  const fns = Array.from({ length: deep - 1 }, (_, i) => `fn f${i}() { f${i + 1}(); }\n`).join('');
  return inGenerate('f0();', `${fns}fn f${deep - 1}() { }\n`);
}

/** `n` variables, which take `n` registers. */
export const lets = (n: number) => Array.from({ length: n }, (_, i) => `let v${i} = 0;`).join(' ');
