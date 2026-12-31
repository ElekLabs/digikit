// The DSP test files of the modules of this repository as the module `virtual:dsp-tests`, so a run in the app needs no
// Node. They are our own code; test files from other folders are not run.
import { fileURLToPath } from 'node:url';
import { testFiles } from '@digi/dsp-test/files';
import type { Plugin } from 'vite';

const root = fileURLToPath(new URL('../../../..', import.meta.url));

/** The default export is each test by the path of its file from the repository's root. */
export function dspTestsModule(): Plugin {
  const id = 'virtual:dsp-tests';
  return {
    name: 'dsp-tests',
    resolveId: (source) => (source === id ? `\0${id}` : undefined),
    load(source) {
      if (source !== `\0${id}`) return;
      const files = testFiles(root);
      const imports = files.map((file, i) => `import t${i} from ${JSON.stringify(`${root}${file}`)};`);
      const entries = files.map((file, i) => `${JSON.stringify(file)}: t${i}`);
      return [...imports, `export default { ${entries.join(', ')} };`].join('\n');
    },
  };
}
