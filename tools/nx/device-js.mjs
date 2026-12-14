// `node tools/nx/device-js.mjs --out FILE PATH...`: the type-stripped build of the TypeScript a device test imports (the `device-js` targets, docs/TESTING.md
// "What a device test's cache key contains"). A device test's key holds this output, not the sources: an edit that leaves the JavaScript alone (a type, a
// comment, formatting) moves no key. One file per task: every path in order, each under a `// <path>` line, comments removed and the text printed by the compiler
// from the syntax tree, so the bytes follow the program. Deterministic: the same sources and compiler give the same file.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ts = createRequire(fileURLToPath(new URL('../../tests/regression/package.json', import.meta.url)))('typescript');

/** A declaration file (`.d.ts`, `.d.mts`, `.d.cts`) holds types only: it has no JavaScript, and the compiler emits nothing for it. */
const isDeclaration = (file) => /\.d\.[cm]?ts$/.test(file);

/** The JavaScript of one TypeScript source: types and comments gone, layout the compiler's own. A declaration file gives the empty text. */
export const strip = (file, text) =>
  isDeclaration(file)
    ? ''
    : ts.transpileModule(text, {
        fileName: file,
        compilerOptions: {
          target: ts.ScriptTarget.ESNext,
          module: ts.ModuleKind.ESNext,
          jsx: ts.JsxEmit.Preserve,
          removeComments: true,
          sourceMap: false,
        },
      }).outputText;

/** True when two texts of the TypeScript file `file` strip to the same JavaScript: the edit between them moves no device test key. */
export const sameProgram = (file, before, after) => strip(file, before) === strip(file, after);

/** The bundle of `files` (paths from the repository root), read below `base`. */
export const bundle = (files, base = '.') =>
  files.map((file) => `// ${file}\n${strip(file, readFileSync(`${base}/${file}`, 'utf8'))}`).join('');

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [flag, out, ...files] = process.argv.slice(2);
  if (flag !== '--out' || !out) throw new Error('usage: device-js.mjs --out FILE PATH...');
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, bundle(files));
}
