// `mise run module:new`: the generator of generator.ts over the files of this repository.
import { fileURLToPath } from 'node:url';
import { flushChanges, FsTree } from 'nx/src/generators/tree.js';
import { optionsFromArgs, USAGE } from './command-line.ts';
import moduleGenerator from './generator.ts';

const ROOT = fileURLToPath(new URL('../../../', import.meta.url));

try {
  const options = optionsFromArgs(process.argv.slice(2));
  if (options === undefined) console.log(USAGE);
  else {
    const tree = new FsTree(ROOT, false);
    const finish = moduleGenerator(tree, options);
    flushChanges(ROOT, tree.listChanges());
    finish();
  }
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
}
