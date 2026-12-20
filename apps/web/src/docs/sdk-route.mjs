import fs from 'node:fs';
import path from 'node:path';

/**
 * The route of an SDK page below `<base>docs/sdk/`, from its collection id (the page's path without `.md`).
 * A folder's index page (`dk/gen/index`) lives at the folder (`dk/gen/`); a header page keeps its `.h`, mirroring the include
 * path (`dk/gen/imports` is `dk/gen/imports.h/`), so a header and a folder of the same name never share a route.
 */
export function sdkRoute(id) {
  if (id === 'index') return '';
  if (id.endsWith('/index')) return id.slice(0, -'index'.length);
  return `${id}.h/`;
}

/** The URL of a page: `base` is the site base, with or without its slashes. */
export const sdkHref = (base, id) => `${base.replace(/\/?$/, '/')}docs/sdk/${sdkRoute(id)}`;

/** The ids of every generated page below `root`. */
export function sdkPageIds(root) {
  return new Set(
    fs
      .readdirSync(root, { recursive: true, encoding: 'utf8' })
      .filter((f) => f.endsWith('.md'))
      .map((f) => f.split(path.sep).join('/').replace(/\.md$/, '')),
  );
}

/**
 * Resolves a relative `.md` link of page `fromId` to the site URL (keeping its `#anchor`). Returns undefined for a link that is not
 * a relative Markdown path; throws when it leaves the tree or names a page that does not exist.
 */
export function resolveSdkLink({ fromId, url, ids, base }) {
  if (!/^[^:#/][^:]*\.md(#.*)?$/.test(url)) return undefined;
  const [target, anchor] = url.split('#');
  const id = path.posix.join(path.posix.dirname(fromId), target).replace(/\.md$/, '');
  if (id.startsWith('..') || !ids.has(id))
    throw new Error(`SDK docs: ${fromId}.md links to ${url}, which is not a page in the SDK tree`);
  return `${sdkHref(base, id)}${anchor ? `#${anchor}` : ''}`;
}

/**
 * Resolves a relative image path of page `fromId` (the story screenshots, `assets/<name>.png` under the SDK tree) to the URL of the static
 * file the site serves as it is (`pages/docs/sdk/assets/`): absolute, so Astro leaves it alone and never converts or resizes it. Undefined
 * for a URL that is not a relative path; throws when it leaves the tree.
 */
export function resolveSdkAsset({ fromId, url, base }) {
  if (/^([a-z][a-z0-9+.-]*:|[/#])/i.test(url)) return undefined;
  const target = path.posix.join(path.posix.dirname(fromId), url);
  if (target.startsWith('..')) throw new Error(`SDK docs: ${fromId}.md uses ${url}, which leaves the SDK tree`);
  return `${base.replace(/\/?$/, '/')}docs/sdk/${target}`;
}
