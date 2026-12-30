// Compiles the scripts that modules ship (modules/*/*/*/generators/*/generate.gen).
// Each gets a generate.compiled.json with its bytes, params and whether it reads the trigs.
// The module build runs no JavaScript. patchkit refuses a file made from another source.
import { createHash } from 'node:crypto';
import { globSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { compile } from '../src/compile.ts';

export function moduleGenerators(root: string): { path: string; text: string }[] {
  const scripts = globSync('modules/*/*/*/generators/*/generate.gen', { cwd: root }).toSorted();
  return scripts.map((script) => {
    const source = readFileSync(join(root, script), 'utf8');
    const result = compile(source);
    const problems = result.diagnostics.map((d) => `${script}:${d.line}:${d.column} ${d.message}`);
    if (!result.ok) throw new Error(problems.join('\n'));
    for (const warning of problems) console.warn(warning);
    // the device does not keep the previous pass's list yet
    if (result.reads.previous) {
      throw new Error(`${script}: reads ctx.previous, which a module's generator does not get yet`);
    }
    const compiled = {
      source: createHash('sha256').update(source).digest('hex'),
      params: result.params.map((p) => ({ name: p.name, min: p.min, max: p.max, default: p.def })),
      trigs: result.reads.trigs,
      bytecode: Buffer.from(result.bytes).toString('hex'),
    };
    const path = join(dirname(script), 'generate.compiled.json');
    return { path, text: `${JSON.stringify(compiled, null, 2)}\n` };
  });
}
