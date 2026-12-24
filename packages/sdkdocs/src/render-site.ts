import { folderTree } from './folder-tree.ts';
import { renderLlmsFull, renderLlmsTxt } from './llms-index.ts';
import { pageOrders } from './front-matter.ts';
import { renderPageWith } from './markdown-page.ts';
import { pagePath } from './page-path.ts';
import type { HeaderDoc } from './header-doc.ts';
import { renderFolderIndex, renderRootIndex } from './site-index.ts';
import type { StoryImages } from './story-images.ts';
import { SymbolIndex } from './symbol-index.ts';

/** Every generated file by its path under the output folder, and how many cross-links the pages hold. */
export interface Site {
  files: Map<string, string>;
  /** The images the pages show (scaled story goldens), by path under the output folder. */
  assets: Map<string, Uint8Array>;
  links: number;
}

/** The whole output: a page per header, the root and folder indexes, `llms.txt` and `llms-full.txt`. */
export function renderSite(headers: readonly HeaderDoc[], title: string, summary: string, stories?: StoryImages): Site {
  const index = new SymbolIndex(headers);
  const files = new Map<string, string>();
  const pictured = (h: HeaderDoc) => (stories?.forHeader(h.path).examples.length ?? 0) > 0;
  const folders = folderTree(headers, pictured);
  const orders = pageOrders(folders);
  let links = 0;
  for (const h of headers) {
    const page = renderPageWith(h, index, orders.pages.get(pagePath(h)), stories);
    files.set(pagePath(h), page.markdown);
    links += page.links;
  }
  const overview = { index, stories };
  files.set('index.md', renderRootIndex(folders, title, summary, overview));
  for (const folder of folders)
    files.set(`${folder.path}/index.md`, renderFolderIndex(folder, folders, orders.folders.get(folder.path), overview));
  files.set('llms.txt', renderLlmsTxt(headers, title, summary));
  files.set('llms-full.txt', renderLlmsFull(headers, stories));
  return { files, assets: stories?.assets() ?? new Map<string, Uint8Array>(), links };
}
