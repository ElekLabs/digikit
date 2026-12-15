import path from 'node:path';
import { fileURLToPath } from 'node:url';

/**
 * A Markdown (mdast) plugin for Astro's processor. The generated pages link each other as relative `.md` paths, which GitHub follows.
 * On the site a page is at `<base>docs/sdk/<id>/` (id = path without `.md`; the root `index` is `<base>docs/sdk/`), so this rewrites
 * every such link and keeps its `#anchor`.
 */
export function sdkLinks({ root, base }) {
  const prefix = `${base.replace(/\/?$/, '/')}docs/sdk/`;
  return {
    name: 'sdk-links',
    link(node, ctx) {
      if (!ctx.fileURL || !/^[^:#/][^:]*\.md(#.*)?$/.test(node.url)) return;
      const [target, anchor] = node.url.split('#');
      const from = path.dirname(fileURLToPath(ctx.fileURL));
      const id = path.relative(root, path.resolve(from, target)).replace(/\.md$/, '');
      ctx.setProperty(node, 'url', `${prefix}${id === 'index' ? '' : `${id}/`}${anchor ? `#${anchor}` : ''}`);
    },
  };
}
