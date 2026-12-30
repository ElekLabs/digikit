// The proofs of the refusal table (runtime/core/tests/refusal/refusal-table.ts) against the test files they name. It is a rule of
// test-contract.mjs and not a test, because it reads test files of many projects: the inputs of `workspace:test-contract` are all `.ts`
// and `.rs` files, so a renamed or removed test is seen. A `fail` or `pass` proof names a test: a Rust `fn` or the title of a `test(` or
// `it(` call, from the start of the name or anywhere in the title; a comment does not count. A `covered` proof that holds only a status
// name has to be in its file, anywhere. The file that proves a code must name the code, too.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// Loaded by path, not with a static import: Nx must not see a dependency from the root project on these two projects.
const TABLE = 'runtime/core/tests/refusal/refusal-table.ts';
const STATUS = 'packages/dk-session/src/gen_proto/status.ts';
/** The module that builds the fixtures of some proofs: it may name the code for the test. */
const SYNTH = 'tests/regression/runtime/synth.ts';

const BLOCK_COMMENT = /^\s*\/\*[\s\S]*?\*\//gm;
const TS_TITLE = /^\s*(?:test|it)(?:\.(?:each|for|skipIf|runIf)\([^\n]*?\))?\(\s*(['"`])((?:\\.|(?!\1)[^\\])*)\1/gm;
const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

const hasTest = (file, source, name) => {
  const code = source.replace(BLOCK_COMMENT, '');
  if (file.endsWith('.rs'))
    return new RegExp(`^\\s*(?:pub(?:\\([^)]*\\))?\\s+)?(?:async\\s+)?fn\\s+${escape(name)}\\w*\\s*[(<]`, 'm').test(
      code,
    );
  return [...code.matchAll(TS_TITLE)].some((m) => m[2].replace(/\\(.)/g, '$1').includes(name));
};

/** What is wrong with the proofs of the table. */
export const refusalProblems = async (root) => {
  const load = (file) => import(pathToFileURL(join(root, file)).href);
  const { ROWS } = await load(TABLE);
  const { LOAD_STATUS } = await load(STATUS);
  const read = (file) => (existsSync(join(root, file)) ? readFileSync(join(root, file), 'utf8') : undefined);
  const fix = `change the row in ${TABLE} to the test that proves the code now`;

  return Object.entries(ROWS).flatMap(([code, row]) => {
    const proofs =
      'fail' in row
        ? [
            ['fail', row.fail],
            ['pass', row.pass],
          ]
        : (row.covered ?? []).map((p) => ['covered', p]);
    const problems = proofs.flatMap(([kind, { file, test }]) => {
      const source = read(file);
      const at = `refusal row ${code} (${kind}): ${file}`;
      if (source === undefined) return [`${at}: the file of the test "${test}" is gone: ${fix}`];
      const mention = kind === 'covered' && /^E_[A-Z_]+$/.test(test);
      if (mention ? source.includes(test) : hasTest(file, source, test)) return [];
      return [`${at}: no test "${test}": ${fix}`];
    });
    if ('fail' in row && problems.length === 0) {
      const number = LOAD_STATUS.find(([, name]) => name === code)?.[0];
      const source = read(row.fail.file) + (read(SYNTH) ?? '');
      if (!source.includes(code) && !source.includes(String(number)))
        problems.push(`refusal row ${code} (fail): ${row.fail.file}: does not name ${code} or ${number}: ${fix}`);
    }
    return problems;
  });
};
