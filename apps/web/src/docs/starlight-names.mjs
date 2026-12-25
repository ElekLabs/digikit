import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

/**
 * The names of Starlight's own markup that starlight.css selects. Starlight does not promise them: an update can rename one, and its rules
 * would then stop applying with no error.
 */
const names = ['sl-sidebar-pane'];

/** Fails the build when a built docs page no longer has one of `names`. */
export const starlightNames = {
  name: 'digi-starlight-names',
  hooks: {
    'astro:build:done': ({ dir }) => {
      const page = fs.readFileSync(fileURLToPath(new URL('docs/sdk/index.html', dir)), 'utf8');
      const gone = names.filter((name) => !page.includes(`<${name}`));
      if (gone.length)
        throw new Error(
          `Starlight no longer writes <${gone.join('>, <')}>: update src/docs/starlight.css and starlight-names.mjs`,
        );
    },
  },
};
