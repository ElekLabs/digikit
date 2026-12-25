import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolveSdkAsset, resolveSdkLink, sdkPageIds } from './sdk-route.mjs';

/**
 * A Markdown (mdast) plugin for Astro's processor. The generated pages link each other as relative `.md` paths, which GitHub follows;
 * on the site this rewrites them to the page routes (`sdkRoute`). Only pages below `root` (the docs collection) are touched; a link
 * that leaves the tree or misses a page fails the build.
 */
export function sdkLinks({ root, base }) {
  const ids = sdkPageIds(root);
  const inTree = (ctx) => {
    if (!ctx.fileURL) return false;
    const rel = path.relative(root, fileURLToPath(ctx.fileURL));
    return !rel.startsWith('..') && !path.isAbsolute(rel);
  };
  return {
    name: 'sdk-links',
    // Starlight writes the title and the menu gives the breadcrumb (PageTitle), so the page's own two lines go
    heading(node, ctx) {
      if (inTree(ctx) && node.depth === 1) ctx.removeNode(node);
    },
    paragraph(node, ctx) {
      const first = node.children[0];
      if (inTree(ctx) && first?.type === 'link' && first.children[0]?.value === 'SDK') ctx.removeNode(node);
    },
    link(node, ctx) {
      if (!ctx.fileURL) return;
      const rel = path.relative(root, fileURLToPath(ctx.fileURL));
      if (rel.startsWith('..') || path.isAbsolute(rel)) return;
      const url = resolveSdkLink({
        fromId: rel.split(path.sep).join('/').replace(/\.md$/, ''),
        url: node.url,
        ids,
        base,
      });
      if (url !== undefined) ctx.setProperty(node, 'url', url);
    },
    // the screenshots are static files served as they are (pages/docs/sdk/assets), not Astro-processed images
    image(node, ctx) {
      if (!ctx.fileURL) return;
      const rel = path.relative(root, fileURLToPath(ctx.fileURL));
      if (rel.startsWith('..') || path.isAbsolute(rel)) return;
      const url = resolveSdkAsset({ fromId: rel.split(path.sep).join('/').replace(/\.md$/, ''), url: node.url, base });
      if (url !== undefined) ctx.setProperty(node, 'url', url);
    },
  };
}
