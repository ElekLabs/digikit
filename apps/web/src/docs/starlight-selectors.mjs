import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Window } from 'happy-dom';

/**
 * The selectors of starlight.css that depend on the markup Starlight writes around our content. Starlight does not promise it: an update
 * can change it, and the rule would then stop applying with no error.
 */
const selectors = [
  // the menu tree, inside our .docs-menu
  '.docs-menu summary span',
  '.docs-menu ul ul summary span',
  '.docs-menu ul ul ul summary span',
  '.docs-menu ul ul a',
  // "On this page" and the menu
  'nav a span',
  // a header page's summary, the first paragraph inside Starlight's wrapper around the Markdown
  '.docs-header > div > p:first-child',
];

/** Fails the build when one of `selectors` is no longer in starlight.css or matches nothing on the built docs pages. */
export const starlightSelectors = {
  name: 'digi-starlight-selectors',
  hooks: {
    'astro:build:done': ({ dir }) => {
      const css = fs.readFileSync(new URL('./starlight.css', import.meta.url), 'utf8');
      const docs = fileURLToPath(new URL('docs/', dir));
      let unmatched = selectors;
      for (const file of fs.readdirSync(docs, { recursive: true })) {
        if (!unmatched.length) break;
        if (!file.endsWith('.html')) continue;
        const page = new new Window().DOMParser().parseFromString(
          fs.readFileSync(path.join(docs, file), 'utf8'),
          'text/html',
        );
        unmatched = unmatched.filter((s) => !page.querySelector(s));
      }
      const gone = selectors.filter((s) => unmatched.includes(s) || !css.includes(`${s} {`));
      if (gone.length)
        throw new Error(
          `Starlight's markup or starlight.css changed: check "${gone.join('", "')}" (starlight-selectors.mjs)`,
        );
    },
  },
};
