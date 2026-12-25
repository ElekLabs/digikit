import fs from 'node:fs';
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
];

/** Fails the build when one of `selectors` is no longer in starlight.css or matches nothing on a built docs page. */
export const starlightSelectors = {
  name: 'digi-starlight-selectors',
  hooks: {
    'astro:build:done': ({ dir }) => {
      const css = fs.readFileSync(new URL('./starlight.css', import.meta.url), 'utf8');
      const html = fs.readFileSync(fileURLToPath(new URL('docs/sdk/index.html', dir)), 'utf8');
      const page = new new Window().DOMParser().parseFromString(html, 'text/html');
      const gone = selectors.filter((s) => !css.includes(`${s} {`) || !page.querySelector(s));
      if (gone.length)
        throw new Error(
          `Starlight's markup or starlight.css changed: check "${gone.join('", "')}" (starlight-selectors.mjs)`,
        );
    },
  },
};
